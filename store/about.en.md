# Neon Skies

A neon bullet-hell roguelite: one fighter, 33 stages, and a sky full of
bullets. Hold fire, graze what you can, and turn the modules you pick up into
a build strong enough to break the final core.

## How to play

- **Move** with the D-pad. Your hitbox is the small white dot at the centre of
  the fighter, not the wings, so you can thread gaps that look too narrow.
- **Hold A to fire.** There is no cooldown to manage; the guns run as long as
  you hold the button.
- **B releases a nova bomb.** It clears every bullet on the field, damages
  everything on screen, and refills slowly, one charge at a time.
- **Start pauses** and offers to retreat. Retreating banks the stage's score
  and shards, so a run that is going badly still pays.

## The campaign

Four sectors of eight stages, a boss at the end of each sector, and a final
boss beyond them: 33 stages in all. Beating a sector's boss moves the
checkpoint, so a new run starts from the sector you reached instead of the
first stage.

**Rift rooms** are timed side dungeons that pay out weapon modules, and
clearing one is worth a detour. **Endless mode** is on the title screen from
the start: the waves keep growing, and every third wave brings elites.
Campaign stages now run eight waves or more, with dense mixed groups and
gold-ringed elites worth three times the shards.

## Between stages

Pick one of three upgrades, then take any module you found. Modules fill four
slots — main gun, side guns, shield and engine — in four rarities, and a
module of the same kind upgrades the one already fitted instead of replacing
it. Fit every piece of a **synergy set** across different slots and its bonus
wakes up: more damage, more hull and shield, extra escorts or critical chance.
Shards buy permanent talents in the hangar, and they unlock the other
thirteen fighters: three are yours from the start, the rest come from sector
bosses or a shard price.

## After the core falls

Breaking the final core opens the **Challenges** menu. **Boss Rush** runs the
four sector bosses back to back with an upgrade between each. **Daily run**
gives everyone the same fixed seed for the calendar day. **Abyss** is a
mirrored, denser campaign that ends on its own final core. **Ascension** lets
you raise the difficulty through eight tiers — enemies gain hull and fire
faster — and clearing a tier banks it. A 32-page **codex** fills with every
enemy and fighter you meet, and is completed when the core falls.

## Tips

- Killing an enemy at close range pays more, so staying low on the screen is
  worth the risk.
- A shielded enemy takes two passes; hit it once to strip the ring.
- The combo bar decays, so keep hitting something rather than hiding.
- In a rift, the timer is the boss. Take the modules and leave.

## Credits

Built with Rust and raylib. Every fighter, enemy, boss, bullet and sound is
drawn and synthesized at runtime, so the package carries no image or audio
files; the only bundled asset is a subset of Source Han Sans CN Bold, under
the SIL Open Font License. Source and a full asset record are in the
repository.
