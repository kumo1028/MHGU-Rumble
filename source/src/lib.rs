// mhgu-rumble v0.1 — hit-accurate attack vibration for MHGURecomp
// (Monster Hunter Generations Ultimate, PC static recompilation)
//
// A Forge plugin: your controller rumbles exactly when your attack LANDS on a
// monster — not when you press the button — with strength tiers in the spirit
// of the Bayonetta 2 / God of War 3 rumble mods (precise timing,
// light/heavy/short/sustained texture).
//
//   Hook 1: FN_HIT @ main text + 0x170968 (absolute 0x370968; the hit-system
//       entry from hitsync.c — "one attack against one target, on every game",
//       r1 = attack object, r2 = target). For the LOCAL hunter's hits it
//       snapshots the monster's per-update state (part damage deltas, KO flag,
//       reaction kind/dir/attacker, EN_REACT) before calling the original,
//       diffs it after, and arms the rumble envelope by tier. Gates mirror
//       hitsync.c hit(): kind==1 (a hunter's) && sane(en) && sane(info);
//       melee (AT_VIA==0): attack type not in {8, 9, 0x45}, player =
//       at[AT_OWNER]; shot (AT_VIA!=0): shell vtable in SHOT_VT, player =
//       at[AT_SHOOTER]; slot_of(player) == local_slot() (our hunter only —
//       remote copies and palicoes are restored by hitsync and must not
//       rumble). Damage = sum of the 38 s16 part deltas minus parts[37] (the
//       KO flag) plus the four "more" state words.
//   Hook 2: nn::hid::detail::SendVibrationValues @ sdk + 0x253290 (absolute
//       0x2653290) — the envelope rides on the game's own 5 ms vibration
//       stream (max-merged into each VibrationValue's low/high band
//       amplitude), so roars and scripted rumble pass through untouched and
//       the game's Vibration option still gates everything.
//
// Envelope: piecewise-linear decay over ENV_DUR ticks (~5 ms each). Tiers by
// damage (KO or top damage → slam):
//   light  lo 0.70           dur 26 ticks (~130 ms)  trapezoid tick
//   med    lo 0.85  hi 0.35  dur 32 ticks            trapezoid
//   heavy  lo 1.00  hi 0.60  dur 36 ticks            double pulse
//   slam   lo 1.00  hi 0.80  dur 60 ticks            double pulse
//   Shots get 3/4 duration (sharper). Low band = body (100-160 Hz), high band
//   = tip texture (300-320 Hz, the game's own preset frequencies).
//
// Addresses verified against deck run logs ("loaded main at 00200000 size
// 02147000", "loaded sdk at 02400000 size 00941000"). Game layout from
// hitsync.c v1.4.0 (runtime/net/hitsync.c, MHGURecomp master fc6f465).
// sane() = hitsync.c:154.

#![no_std]

use core::sync::atomic::{AtomicU32, Ordering};
use forge::log::prelude::*;
use forge::Plugin as _;

// ── Tunables ────────────────────────────────────────────────────────────────
const T_MED: i32 = 8; // damage < T_MED → light tier
const T_HEAVY: i32 = 20; // damage < T_HEAVY → med tier
const T_SLAM: i32 = 30; // damage < T_SLAM → heavy tier, else slam
const SHOT_DUR_NUM: u32 = 3; // shot duration scale: 3/4 (sharper, quicker)
const SHOT_DUR_DEN: u32 = 4;

// ── Addresses ───────────────────────────────────────────────────────────────
const FN_HIT_OFF: u32 = 0x170968; // main-text-relative (absolute 0x370968)
const SDK_BASE: u32 = 0x2400000; // sdk module base
const SEND_VIB_OFF: u32 = 0x253290; // sdk-image-relative: detail::SendVibrationValues

// ── Game layout (hitsync.c v1.4.0) ──────────────────────────────────────────
const AT_OWNER: u32 = 0x0c; // attack: its player (via==0), or the object that made it (a shell)
const AT_VIA: u32 = 0x10; // u8, 0 = the weapon itself; else thrown/fired
const AT_TYPE: u32 = 0x3a; // u8, 8/9/0x45 = shots
const AT_KIND: u32 = 0x6d; // u8, 1 = a hunter's
const KIND_HUNTER: u8 = 1;
const AT_NO_PLAYER: u32 = 0x6e; // u8, 0 = AT_SHOOTER valid
const AT_SHOOTER: u32 = 0x70; // its player (with AT_VIA != 0)
const EN_INFO: u32 = 0x1428; // monster: status block pointer
const EN_REACT: u32 = 0x142c; // monster: f32 + bytes the hit sets (read by its update)
const G_SPLAYER: u32 = 0x1a85b58; // sPlayer *: +0x1c the 4 player slots
const G_MEMBER: u32 = 0x1a8ca48; // +0x30: the local player's slot
const I_FLAGS: u32 = 0x3a0; // info: u16 flags
const P_KIND: u32 = 0x484; // info: u8 reaction kind (+0x485 its byte, +0x486 s16 dir)
const P_DIR: u32 = 0x486;
const P_PARTS: u32 = 0x488; // info: s16 ×38 part damage (parts[37] = KO flag)
const P_KO: u32 = 0x4d2; // info: s16 KO (parts[37])
const P_MORE: u32 = 0x4d8; // info: s16 ×4 more state
const P_FLAGS: u32 = 0x4e0; // info: u32 flags
const P_SLOT: u32 = 0x4e4; // info: u8 attacker slot
const SHOT_VT: [u32; 5] = [0x1961870, 0x1961a08, 0x1960820, 0x19609b8, 0x1960b50];

// sane() — hitsync.c:154: guest heap range, 4-aligned.
#[inline]
fn sane(a: u32) -> bool {
    a >= 0x08000000 && a < 0xF0000000 && (a & 3) == 0
}

// ── Memory helpers (guest memory is direct-mapped host memory in this port) ──
#[inline]
fn rd8(a: u32) -> u8 {
    unsafe { (a as *const u8).read_volatile() }
}
#[inline]
fn rd16u(a: u32) -> u16 {
    unsafe { (a as *const u16).read_volatile() }
}
#[inline]
fn rd16s(a: u32) -> i16 {
    unsafe { (a as *const u16).read_volatile() as i16 }
}
#[inline]
fn rd32(a: u32) -> u32 {
    unsafe { (a as *const u32).read_volatile() }
}
#[inline]
fn rf32(a: u32) -> f32 {
    f32::from_bits(rd32(a))
}
#[inline]
fn wf32(a: u32, v: f32) {
    unsafe { (a as *mut u32).write_volatile(v.to_bits()) }
}

// no_std has no f32::sqrt — bit-hack seed + 3 Newton-Raphson iterations
// (~1e-7 relative, far more than rumble amplitudes need).
#[inline]
fn fsqrt(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut y = f32::from_bits(0x1FBD1DF5 + (x.to_bits() >> 1));
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y
}

// ── Player slots (hitsync.c:179-199) ────────────────────────────────────────
fn local_slot() -> i32 {
    let mem = rd32(G_MEMBER);
    if !sane(mem) {
        return -1;
    }
    let s = rd32(mem + 0x30) as i32;
    if s >= 0 && s < 4 {
        s
    } else {
        -1
    }
}

fn slot_of(player: u32) -> i32 {
    let sp = rd32(G_SPLAYER);
    if !sane(sp) || !sane(player) {
        return -1;
    }
    for i in 0..4u32 {
        if rd32(sp + 0x1c + 4 * i) == player {
            return i as i32;
        }
    }
    -1
}

// ── Envelope state (hit hook arms it, vibration hook drains it; both on the
// game thread — single writer, relaxed atomics) ──────────────────────────────
static ENV_LO: AtomicU32 = AtomicU32::new(0); // milli-amplitude, low band, 0..1000
static ENV_HI: AtomicU32 = AtomicU32::new(0); // milli-amplitude, high band, 0..1000
static ENV_FLO: AtomicU32 = AtomicU32::new(0); // low-band frequency in Hz (f32 bits)
static ENV_FHI: AtomicU32 = AtomicU32::new(0); // high-band frequency in Hz (f32 bits)
static ENV_SHAPE: AtomicU32 = AtomicU32::new(0); // 0 = power decay, 1 = double pulse, 2 = trapezoid
static ENV_TICKS: AtomicU32 = AtomicU32::new(0); // remaining ~5 ms ticks
static ENV_DUR: AtomicU32 = AtomicU32::new(1); // total ticks the envelope decays over

// Arm (or extend) the envelope: keep whichever band is currently stronger
// (decayed or new), refresh the duration. Single writer (game thread) →
// plain load/store.
fn arm(lo_milli: u32, hi_milli: u32, freq_lo: f32, freq_hi: f32, dur: u32, shape: u32) {
    let ticks = ENV_TICKS.load(Ordering::Relaxed);
    let dur0 = ENV_DUR.load(Ordering::Relaxed);
    let ratio = if ticks > 0 && dur0 > 0 {
        ticks as f32 / dur0 as f32
    } else {
        0.0
    };
    let eff_lo = ENV_LO.load(Ordering::Relaxed) as f32 * ratio;
    let eff_hi = ENV_HI.load(Ordering::Relaxed) as f32 * ratio;
    ENV_LO.store(eff_lo.max(lo_milli as f32) as u32, Ordering::Relaxed);
    ENV_HI.store(eff_hi.max(hi_milli as f32) as u32, Ordering::Relaxed);
    ENV_FLO.store(freq_lo.to_bits(), Ordering::Relaxed);
    ENV_FHI.store(freq_hi.to_bits(), Ordering::Relaxed);
    ENV_SHAPE.store(shape, Ordering::Relaxed);
    ENV_TICKS.store(dur, Ordering::Relaxed);
    ENV_DUR.store(dur.max(1), Ordering::Relaxed);
}

// ── Pre-hit snapshot (mirrors hitsync.c Snap: parts, KO, more, kind/dir, flags, react) ──
struct Snap {
    parts: [i16; 38],
    more: [i16; 4],
    ko: i16,
    kind: u8,
    kindb: u8,
    dir: i16,
    att: u8,
    flags: u32,
    info_flags: u16,
    react_f: f32,
}

unsafe fn snap_take(en: u32, info: u32) -> Snap {
    let mut s = Snap {
        parts: [0; 38],
        more: [0; 4],
        ko: 0,
        kind: 0,
        kindb: 0,
        dir: 0,
        att: 0,
        flags: 0,
        info_flags: 0,
        react_f: 0.0,
    };
    for i in 0..38u32 {
        s.parts[i as usize] = rd16s(info + P_PARTS + 2 * i);
    }
    for i in 0..4u32 {
        s.more[i as usize] = rd16s(info + P_MORE + 2 * i);
    }
    s.ko = rd16s(info + P_KO);
    s.kind = rd8(info + P_KIND);
    s.kindb = rd8(info + P_KIND + 1);
    s.dir = rd16s(info + P_DIR);
    s.att = rd8(info + P_SLOT);
    s.flags = rd32(info + P_FLAGS);
    s.info_flags = rd16u(info + I_FLAGS);
    s.react_f = rf32(en + EN_REACT);
    s
}

struct Cand {
    snap: Snap,
    info: u32,
    shot: bool,
}

// Gate + snapshot, or None when this FN_HIT call is not "our hunter hitting a
// monster". Mirrors hitsync.c hit(): kind, sane info, shot/melee resolution,
// slot == me.
unsafe fn try_snap(at: u32, en: u32) -> Option<Cand> {
    if !sane(at) || !sane(en) {
        return None;
    }
    if rd8(at + AT_KIND) != KIND_HUNTER {
        return None;
    }
    let info = rd32(en + EN_INFO);
    if !sane(info) {
        return None;
    }
    let via = rd8(at + AT_VIA);
    let (shot, player) = if via != 0 {
        // shot_of (hitsync.c:169): a bow/bowgun shell's attack from a hunter
        if rd8(at + AT_NO_PLAYER) != 0 {
            return None;
        }
        let shell = rd32(at + AT_OWNER);
        if !sane(shell) {
            return None;
        }
        let vt = rd32(shell);
        let mut is_shot = false;
        for i in 0..SHOT_VT.len() {
            if vt == SHOT_VT[i] {
                is_shot = true;
            }
        }
        if !is_shot {
            return None;
        }
        (true, rd32(at + AT_SHOOTER))
    } else {
        let t = rd8(at + AT_TYPE);
        if t == 8 || t == 9 || t == 0x45 {
            return None; // shot types on the melee path: hitsync skips them
        }
        (false, rd32(at + AT_OWNER))
    };
    if !sane(player) {
        return None;
    }
    let slot = slot_of(player);
    let me = local_slot();
    if slot < 0 || me < 0 || slot != me {
        return None; // not our hunter (remote copies, palicoes, other players)
    }
    Some(Cand {
        snap: snap_take(en, info),
        info,
        shot,
    })
}

// Diff the snapshot against the state the original call left behind, tier it,
// arm the envelope.
unsafe fn after_hit(c: &Cand, en: u32) {
    let s = &c.snap;
    let info = c.info;
    // Damage = sum of the 38 part-delta slots (minus parts[37], the KO flag)
    // plus the four "more" state words.
    let mut damage = 0i32;
    for i in 0..38u32 {
        let d = (rd16s(info + P_PARTS + 2 * i) - s.parts[i as usize]) as i32;
        if i != 37 {
            damage += d; // parts[37] is the KO flag, not damage
        }
    }
    for i in 0..4u32 {
        damage += (rd16s(info + P_MORE + 2 * i) - s.more[i as usize]) as i32;
    }
    let dko = rd16s(info + P_KO) - s.ko;
    let kind_a = rd8(info + P_KIND);
    let kindb_a = rd8(info + P_KIND + 1);
    let dir_a = rd16s(info + P_DIR);
    let att_a = rd8(info + P_SLOT);
    let flags_a = rd32(info + P_FLAGS);
    let iflags_a = rd16u(info + I_FLAGS);
    let react_a = rf32(en + EN_REACT);
    // "any" — hitsync report_send's change detection (kind/dir/attacker = the reaction won)
    let kind_won = kind_a != s.kind || kindb_a != s.kindb || dir_a != s.dir || att_a != s.att;
    let react_ch = react_a.to_bits() != s.react_f.to_bits();
    let dflags = flags_a & !s.flags;
    let diflags = iflags_a & !s.info_flags;

    if damage == 0 && !kind_won && dko == 0 && dflags == 0 && diflags == 0 && !react_ch {
        return; // nothing changed: a window-overlap frame with no registered hit
    }
    if damage == 0 && !kind_won && dko == 0 {
        return; // status/flag churn only — no felt hit
    }

    // Tier: KO or top damage → slam; base by damage.
    let tier = if dko != 0 || damage >= T_SLAM {
        3
    } else if damage >= T_HEAVY {
        2
    } else if damage >= T_MED {
        1
    } else {
        0
    };
    // Heft/finesse split: low band pushed into the 100-160 Hz bass zone with
    // bigger amplitude; high band at 300-320 Hz (the game's own preset freq)
    // for fine texture. Light/med also get a hi band (body + tip); trapezoid
    // shape = meaty, sustained pulse; double pulse for heavy/slam.
    let (lo, hi, flo, fhi, dur, shape) = match tier {
        0 => (700u32, 250u32, 160.0, 320.0, 26u32, 2u32),
        1 => (850, 350, 150.0, 320.0, 32, 2),
        2 => (1000, 600, 120.0, 300.0, 36, 1),
        _ => (1000, 800, 100.0, 320.0, 60, 1),
    };
    let dur = if c.shot {
        (dur * SHOT_DUR_NUM / SHOT_DUR_DEN).max(4)
    } else {
        dur
    };
    arm(lo, hi, flo, fhi, dur, shape);
}

// ── Hook 1: FN_HIT — the hit system, one attack × one target ────────────────
#[forge::hook(offset = 0x170968)]
fn fn_hit(r0: u32, r1: u32, r2: u32) -> u32 {
    unsafe {
        let cand = try_snap(r1, r2);
        let ret = original!(r0, r1, r2);
        if let Some(c) = &cand {
            after_hit(c, r2);
        }
        ret
    }
}

// ── Hook 2: SendVibrationValues — the injection vehicle (two bands) ─────────
#[forge::hook(offset = 0x253290)]
fn send_vibration_values(handles: u32, values: u32, count: i32) -> i32 {
    unsafe {
        // Merge the envelope into every entry's low/high band amplitudes (max),
        // then decay one tick. VibrationValue = 16 bytes: amp_lo, freq_lo,
        // amp_hi, freq_hi (all f32). NOTE: `values` is an SDK heap buffer
        // (deck log: 0x2ce5c34) — BELOW the guest heap range sane() checks —
        // so use this loose bound, or the merge never runs.
        let ticks = ENV_TICKS.load(Ordering::Relaxed);
        let n = if count > 0 && count <= 64 && values != 0 && values < 0x30000000 {
            count as u32
        } else {
            0
        };
        if ticks > 0 && n > 0 {
            let dur = ENV_DUR.load(Ordering::Relaxed).max(1) as f32;
            // t^1.5 power decay — sharp attack, slower tail ("meaty" texture).
            // Each band's frequency rides along with its amplitude in the
            // max-merge.
            let t = ticks as f32 / dur;
            let shape = ENV_SHAPE.load(Ordering::Relaxed);
            // shape 1 = double pulse: peak 1.0 at t=1, dip 0.2 at t=0.6,
            // secondary peak 0.8 at t=0.35, tail to 0. shape 2 = trapezoid:
            // rise 20% → sustain 30% → decay 50% — a meaty, sustained pulse
            // instead of the short staccato tick.
            let env = if shape == 1 {
                if t > 0.6 {
                    0.2 + 2.0 * (t - 0.6)
                } else if t > 0.35 {
                    0.8 - 2.4 * (t - 0.35)
                } else {
                    2.2857 * t
                }
            } else if shape == 2 {
                if t < 0.2 {
                    t / 0.2
                } else if t < 0.5 {
                    1.0
                } else {
                    (1.0 - t) / 0.5
                }
            } else {
                t * fsqrt(t)
            };
            let cur_lo = ENV_LO.load(Ordering::Relaxed) as f32 * env / 1000.0;
            let cur_hi = ENV_HI.load(Ordering::Relaxed) as f32 * env / 1000.0;
            let flo = f32::from_bits(ENV_FLO.load(Ordering::Relaxed));
            let fhi = f32::from_bits(ENV_FHI.load(Ordering::Relaxed));
            let mut i = 0;
            while i < n {
                let slot = values + i * 16;
                let lo = rf32(slot);
                if cur_lo > lo {
                    wf32(slot, cur_lo);
                    wf32(slot + 4, flo);
                }
                let hi = rf32(slot + 8);
                if cur_hi > hi {
                    wf32(slot + 8, cur_hi);
                    wf32(slot + 12, fhi);
                }
                i += 1;
            }
        }
        if ticks > 0 {
            ENV_TICKS.store(ticks - 1, Ordering::Relaxed);
        }
        original!(handles, values, count)
    }
}

struct RumblePlugin;

#[forge::plugin]
impl forge::Plugin for RumblePlugin {
    const NAME: &'static str = "mhgu-rumble";

    fn new() -> Self {
        // Forge already initialises the log; ignore the SetLoggerError instead of panicking.
        let _ = forge::log::init();
        let text = forge::mem::text_addr();
        let hit_addr = text + FN_HIT_OFF;
        let vib_addr = SDK_BASE + SEND_VIB_OFF;
        info!(
            "mhgu-rumble v0.1: hit@{:#08x} vib@{:#08x} text@{:#08x} tiers dmg<{}<{}<{} shotdur={}/{} firstword@hit={:#010x}",
            hit_addr,
            vib_addr,
            text,
            T_MED,
            T_HEAVY,
            T_SLAM,
            SHOT_DUR_NUM,
            SHOT_DUR_DEN,
            unsafe { rd32(hit_addr) }
        );
        forge::install_hook!(text, fn_hit);
        forge::install_hook!(SDK_BASE, send_vibration_values);
        info!("mhgu-rumble v0.1 hooks installed (hit-accurate rumble)");
        Self
    }
}