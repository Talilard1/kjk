//! The probes of a player's Force Crush (`force::one_press`;
//! `kjk sim probes --only "force crush"`), on the proving ground, no install. A made-up
//! impact script stands in for the game's own:
//! - one press runs the script, costs the points of the power once and plays its clip.
//!   Nobody is gripped or carried. The one it is cast at cannot act for 0.65 seconds longer
//!   than the script says, takes its damage as much later, stays where it is and is thrown
//!   down at that moment;
//! - a press at nobody and a press at a droid cost nothing and do nothing, and a second
//!   press at one who is in the air or on the ground does nothing either;
//! - without the script Force Crush is Jedi Academy's grip, and it always is for a character
//!   that no player controls;
//! - Force Kill and Force Choke are grips all the time.

use script_ncs::asm::{Expr, action, call, script};
use script_ncs::catalog::Catalog;

use super::{Fighting, Id, Player, SimWorld};
use crate::combat::effects::state;
use crate::combat::force::{Gesture, Power, Shapes};
use crate::combat::sheet::{Rows, factions, flags};
use crate::combat::spells::{FORCE_POWER_FORCE_CRUSH, FORCE_POWER_KILL};
use crate::combat::{Fighter, Sheet};
use crate::input::{Command, Seat, TickInput, buttons};
use crate::module::{ObjectData, ObjectKind, Placement, Repute};
use crate::probe::{Checks, check};
use crate::script::{Menu, Talent, Talents};
use crate::snapshot::{Kind, SimId};
use crate::{StepReason, WorldConfig};

const MSEC: u32 = 50;
/// What each power costs (whole Force points).
const KILL_COSTS: u16 = 15;
const CRUSH_COSTS: u16 = 60;
/// How long the script holds the one it is cast at, when it hurts it (ms), and by how
/// much (whole hit points).
const HOLDS_MS: u64 = 2000;
const HURTS_AT_MS: u64 = 1640;
const DAMAGE: i32 = 7;
/// How much later than that all of it is in a player's cast (`force.crush.longer_ms`, ms).
const LONGER_MS: u64 = 650;
/// Force Crush's cast: how long, and its clip (`forcecrush`).
const CAST_MS: u16 = 2000;
const CLIP: u16 = 10_459;
/// Where the Jedi stands in the room, looking along +Y (`LOOKS`, 90°), and where the one
/// before it does (metres). The distance is more than the grips reach and less than these
/// powers do.
const JEDI_AT: (f32, f32) = (-2.5, -5.3);
const FOE_AT: (f32, f32) = (-2.5, 5.3);
const LOOKS: [i16; 3] = [0, 16_384, 0];

const CATALOG: &str = r#"
int DURATION_TYPE_INSTANT = 0;
int DURATION_TYPE_TEMPORARY = 1;
int DAMAGE_TYPE_UNIVERSAL = 8;
// 0
void ApplyEffectToObject(int nDurationType, effect eEffect, object oTarget, float fDuration = 0.0f);
// 1
effect EffectDamage(int nDamageAmount, int nDamageType = DAMAGE_TYPE_UNIVERSAL, int nDamagePower = 0);
// 2
effect EffectCrush();
// 3
object GetSpellTargetObject();
// 4
int GetSpellId();
// 5
string IntToString(int nInteger);
// 6
void SetCustomToken(int nCustomTokenNumber, string sTokenValue);
// 7
void DelayCommand(float fSeconds, action aActionToDelay);
"#;

/// The impact. Custom token 7 tells which power it runs as.
fn impact() -> Result<fmt_odyssey::ncs::Ncs, String> {
    let catalog = Catalog::parse(CATALOG).map_err(|e| format!("{e:?}"))?;
    let applies = |duration: i32, effect: Expr, seconds: f32| {
        call(
            "ApplyEffectToObject",
            [
                Expr::Int(duration),
                effect,
                call("GetSpellTargetObject", []),
                Expr::Float(seconds),
            ],
        )
    };
    let hurt = call(
        "EffectDamage",
        [Expr::Int(DAMAGE), Expr::Int(8), Expr::Int(0)],
    );
    let runs_as = call("IntToString", [call("GetSpellId", [])]);
    script(
        &catalog,
        &[
            call("SetCustomToken", [Expr::Int(7), runs_as]),
            applies(1, call("EffectCrush", []), HOLDS_MS as f32 / 1000.0),
            call(
                "DelayCommand",
                [
                    Expr::Float(HURTS_AT_MS as f32 / 1000.0),
                    action([applies(0, hurt, 0.0)]),
                ],
            ),
        ],
    )
}

/// A Jedi who knows only Force Kill and Force Crush, and cannot die.
fn caster() -> Sheet {
    let mut jedi = Sheet::dev_jedi();
    jedi.powers = Rows::default()
        .with(FORCE_POWER_KILL)
        .with(FORCE_POWER_FORCE_CRUSH);
    jedi.flags |= flags::TSL | flags::IMMORTAL;
    jedi
}

/// The hostile one it casts at.
fn foe(more: u16) -> Sheet {
    let mut foe = Sheet {
        faction: factions::HOSTILE_1,
        max_hp: 200,
        ..Sheet::dev_soldier()
    };
    foe.flags |= more;
    foe
}

/// A world on the proving ground with the Jedi, `foe` before it, and the script of Force
/// Crush if `scripted`.
fn world(foe: Option<Sheet>, scripted: bool) -> Result<(SimWorld, SimId, Option<SimId>), String> {
    let ground = crate::determinism::proving_ground();
    let mut data = (**ground.module().ok_or("the ground has no module")?).clone();
    data.game = "tsl".into();
    data.repute = Repute::at_war([factions::PLAYER, factions::HOSTILE_1]);
    let (kill, crush) = (
        usize::from(FORCE_POWER_KILL),
        usize::from(FORCE_POWER_FORCE_CRUSH),
    );
    let size = crush + 1;
    data.force_costs = vec![0; size];
    data.force_costs[kill] = KILL_COSTS;
    data.force_costs[crush] = CRUSH_COSTS;
    if let Some(foe) = foe {
        data.placements.push(Placement::Own(ObjectData {
            sheet: Some(foe),
            template: "foe".into(),
            ..ObjectData::bare(
                ObjectKind::Creature,
                "foe",
                crate::determinism::ground_point(FOE_AT.0, FOE_AT.1, 0.0),
            )
        }));
    }
    let mut spells = vec![Talent::default(); size];
    let mut impacts = vec![String::new(); size];
    for row in [kill, crush] {
        spells[row] = Talent {
            menu: Menu::Hostile,
            hostile: true,
            reach_dm: 150,
            maxcr: 3,
            cast_ms: 1330,
            ..Talent::default()
        };
    }
    spells[crush].cast_ms = CAST_MS;
    spells[crush].cast_clips = [CLIP, 0];
    let mut scripts = Vec::new();
    if scripted {
        impacts[crush] = "probe_crush".into();
        scripts.push(("probe_crush", impact()?));
    }
    let talents = Talents {
        spells,
        impacts,
        ..Talents::default()
    };
    let library = crate::probe::library_with(CATALOG, scripts, talents).with_shapes(Shapes::new());
    let level = ground.with_module(data).with_scripts(library);
    let config = WorldConfig {
        sheet: caster(),
        ..WorldConfig::one_seat()
    };
    let mut world = SimWorld::new(config, level).map_err(|e| e.to_string())?;
    let start = world.snapshot();
    let jedi = start.body(Seat(0)).ok_or("no player")?.id;
    let foe = (start.entities.iter())
        .find(|entity| matches!(entity.kind, Kind::Object(ObjectKind::Creature, _)))
        .map(|entity| entity.id);
    let at = crate::script::standing(crate::determinism::ground_point(JEDI_AT.0, JEDI_AT.1, 0.0));
    let mut bodies = world.world.query::<(&Id, &mut Player)>();
    for (id, mut body) in bodies.iter_mut(&mut world.world) {
        if id.0 == jedi {
            body.0.origin[0] = at[0];
            body.0.origin[1] = at[1];
        }
    }
    Ok((world, jedi, foe))
}

fn step(world: &mut SimWorld, command: Command) {
    let mut input = TickInput::default();
    input.insert(Seat(0), command);
    let tick = world.tick() + 1;
    crate::step(world, tick, &input, MSEC, StepReason::Authority);
}

fn seen(world: &mut SimWorld, who: SimId) -> Option<(Fighter, crate::math::Vec3)> {
    let mut bodies = world.world.query::<(&Id, &Fighting, &Player)>();
    bodies
        .iter(&world.world)
        .find(|(id, ..)| id.0 == who)
        .map(|(_, fighting, body)| (fighting.0, body.0.origin))
}

fn now(world: &SimWorld) -> u64 {
    world.world.resource::<super::Clock>().time_ms
}

/// Nothing pressed.
fn waits() -> Command {
    Command {
        angles: LOOKS,
        ..Command::default()
    }
}

fn press(row: u16) -> Command {
    Command {
        force: row,
        buttons: buttons::FORCE_POWER,
        ..waits()
    }
}

/// One press of Force Crush at a soldier 10.6 m away, and what comes of it.
fn crushes() -> Result<String, String> {
    let row = FORCE_POWER_FORCE_CRUSH;
    let (mut world, jedi, them) = world(Some(foe(0)), true)?;
    let them = them.ok_or("no soldier")?;
    step(&mut world, waits());
    let (before, stood) = seen(&mut world, them).ok_or("no soldier")?;
    let full = seen(&mut world, jedi).ok_or("no Jedi")?.0.fp;
    step(&mut world, press(row));
    let start = now(&world);
    let (caster, _) = seen(&mut world, jedi).ok_or("no Jedi")?;
    let paid = full - caster.fp;
    let clip = caster.acting.map_or(0, |acting| acting.animation);
    let hand = caster.force.hand.map(|(gesture, _)| gesture);
    let (mut gripped, mut held_to, mut hurt_at, mut down_at) = (false, 0, None, None);
    let mut moved: f32 = 0.0;
    while now(&world) < start + HOLDS_MS + LONGER_MS + 600 {
        step(&mut world, press(row).idle());
        let at = now(&world);
        gripped |= seen(&mut world, jedi).is_some_and(|(f, _)| f.force.channel.is_some());
        let (fighter, origin) = seen(&mut world, them).ok_or("no soldier")?;
        gripped |= fighter.force.gripped_by.is_some();
        if (fighter.effects.top_state(at)).is_some_and(|held| held.of == state::CRUSH) {
            held_to = at - start;
            let across = [origin[0] - stood[0], origin[1] - stood[1], 0.0];
            moved = crate::math::fmax(moved, crate::math::length(across));
        }
        if hurt_at.is_none() && fighter.hp < before.hp {
            hurt_at = Some((at - start, before.hp - fighter.hp));
        }
        if down_at.is_none() && fighter.saber.floored() {
            down_at = Some(at - start);
        }
    }
    let tokens = world.snapshot().talk.tokens;
    let ran_as = tokens.get(&7).map(ToString::to_string);
    let step_ms = u64::from(MSEC);
    let near = |at: u64, wanted: u64| at.abs_diff(wanted) <= 2 * step_ms;
    let good = ran_as == Some(FORCE_POWER_FORCE_CRUSH.to_string())
        && paid == i32::from(CRUSH_COSTS) * 100
        && (clip, hand) == (CLIP, Some(Gesture::Cast))
        && !gripped
        && near(held_to, HOLDS_MS + LONGER_MS)
        && hurt_at.is_some_and(|(at, by)| near(at, HURTS_AT_MS + LONGER_MS) && by == DAMAGE * 100)
        && down_at.is_some_and(|at| near(at, HURTS_AT_MS + LONGER_MS))
        && moved < 1.0;
    check(
        good,
        format!(
            "ran as {ran_as:?}, paid {paid}, clip {clip}, hand {hand:?}, gripped {gripped}, \
             held for {held_to} ms and moved {moved:.2} units, hurt at {hurt_at:?}, down at {down_at:?} ms"
        ),
    )
}

/// What a press of Force Crush at `foe` costs, and whether it holds them.
fn costs_at(foe: Option<Sheet>) -> Result<(i32, bool), String> {
    let (mut world, jedi, them) = world(foe, true)?;
    step(&mut world, waits());
    let full = seen(&mut world, jedi).ok_or("no Jedi")?.0.fp;
    step(&mut world, press(FORCE_POWER_FORCE_CRUSH));
    let paid = full - seen(&mut world, jedi).ok_or("no Jedi")?.0.fp;
    // The power's script holds the one it hits a moment after the press.
    for _ in 0..4 {
        step(&mut world, press(FORCE_POWER_FORCE_CRUSH).idle());
    }
    let at = now(&world);
    let held = match them {
        Some(them) => (seen(&mut world, them).ok_or("no foe")?.0)
            .effects
            .top_state(at)
            .is_some(),
        None => false,
    };
    Ok((paid, held))
}

/// A press at nobody and one at a droid cost nothing, and the droid is not held.
fn spares() -> Result<String, String> {
    let nobody = costs_at(None)?;
    let droid = costs_at(Some(foe(flags::DROID)))?;
    let soldier = costs_at(Some(foe(0)))?;
    check(
        nobody == (0, false)
            && droid == (0, false)
            && soldier == (i32::from(CRUSH_COSTS) * 100, true),
        format!("cost and hold at nobody {nobody:?}, a droid {droid:?}, a soldier {soldier:?}"),
    )
}

/// How long the soldier is pressed at, in seconds. The Force takes about 20 of them to come
/// back far enough for a second cast.
const PRESSED_FOR_S: u32 = 45;

/// Presses at one soldier, one every 100 ms. The soldier is never crushed while it is still
/// in the air or on the ground, so it gets up between two casts.
fn never_kept_down() -> Result<String, String> {
    let (mut world, _, them) = world(Some(foe(flags::IMMORTAL)), true)?;
    let them = them.ok_or("no soldier")?;
    step(&mut world, waits());
    let (mut casts, mut from_the_ground, mut was_held, mut was_down) = (0, 0, false, false);
    for n in 0..PRESSED_FOR_S * 1000 / MSEC {
        let command = press(FORCE_POWER_FORCE_CRUSH);
        let command = if n % 2 == 0 { command } else { command.idle() };
        step(&mut world, command);
        let at = now(&world);
        let (fighter, _) = seen(&mut world, them).ok_or("no soldier")?;
        let held = (fighter.effects.top_state(at)).is_some_and(|held| held.of == state::CRUSH);
        if held && !was_held {
            casts += 1;
            from_the_ground += u32::from(was_down);
        }
        (was_held, was_down) = (held, fighter.saber.floored());
    }
    check(
        casts >= 2 && from_the_ground == 0,
        format!("{casts} casts in {PRESSED_FOR_S} s, {from_the_ground} at one who was still down"),
    )
}

/// What the power button casts with each power, for a player and for a character that the
/// game controls. With the script a player's Force Crush is cast by it. All others have Jedi
/// Academy's grip of level 3 then, and without the script everybody has. Force Kill and Force
/// Choke are grips either way.
fn shapes() -> Result<String, String> {
    use crate::combat::force::selected;
    use crate::combat::spells::FORCE_POWER_CHOKE;
    let rows = [FORCE_POWER_KILL, FORCE_POWER_FORCE_CRUSH, FORCE_POWER_CHOKE];
    let known = rows.into_iter().fold(Rows::default(), Rows::with);
    let of = |scripted: bool, player: bool| -> Result<_, String> {
        let (world, ..) = world(None, scripted)?;
        let level = world.level();
        let library = level.scripts().ok_or("no scripts")?;
        Ok(rows.map(|row| {
            let cast = selected(&known, row, player, Some(&**library));
            cast.map(|(power, tier, _)| (power, tier))
        }))
    };
    let grip = |tier: u8| Some((Power::Grip, tier));
    let script = Some((Power::Scripted, 1));
    let (own, others, without) = (of(true, true)?, of(true, false)?, of(false, true)?);
    check(
        own == [grip(3), script, grip(2)]
            && others.iter().all(|cast| *cast == grip(3))
            && without == [grip(3), grip(3), grip(2)],
        format!(
            "a player casts {own:?} with the script and {without:?} without it, and the others \
             cast {others:?}"
        ),
    )
}

pub fn probes() -> Checks {
    vec![
        ("force_crush_crushes", crushes()),
        ("force_crush_spares_droids_and_nobody", spares()),
        ("force_crush_never_keeps_anyone_down", never_kept_down()),
        ("only_a_players_force_crush_crushes", shapes()),
    ]
}
