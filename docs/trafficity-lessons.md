# What players dislike about Trafficity, and what Roadwright should do

Trafficity (Steam app 5185750, by Onramp Games) is a road-building traffic
game close to Roadwright. On Steam it is rated "Mixed", about 68% positive
from about 549 reviews. These notes list what its players complain about, so
that Roadwright does not make the same mistakes.

Written 2026-12-09. The sample is small: about ten top-rated Steam reviews,
the Steam discussion titles and one review summary. We found no Reddit
threads. Some points come only from thread titles, and the quotes are close
paraphrases, not exact words.

## 1. The road tool (the most common complaint)

What players say:

- A road cannot be upgraded in place. You have to bulldoze it and build it
  again.
- There is no key to switch the bulldozer on and off. Players call the
  bulldozer "beyond infuriating" and "very unintuitive".
- Building roads feels like a fight. Slip roads are hard to make.
- The space kept around buildings makes roads delete things by accident.
- There are no roundabouts with two or more lanes, and the old roundabout
  tool was taken out.

What Roadwright should do:

- Let the player upgrade or change a road in place: lanes, one-way, kind.
- Give bulldoze its own key, and show clearly what a click will remove
  before it happens.
- Never delete a building or a road as a side effect of placing something.
  Refuse the placement and say why instead.
- Make slip roads and ramps easy to draw (see `ramp-research.md`).
- Offer roundabouts in more than one size and lane count, and do not take a
  tool away once players rely on it.

## 2. Traffic that locks up (the topic players discuss most)

What players say:

- Cars stop and never start again. A car waits for a spot that another car
  already holds, and the whole area locks up.
- Merging is bad, so freeways clog.
- Cars pick poor routes. Players blame the missing U-turns.
- Cars ignore "KEEP CLEAR" markings.

What Roadwright should do:

- Cars must never deadlock. A car that waits must be able to give up its
  claim or find another way. Write tests for the cases that lock up.
- Make merging work: a car that merges should find a gap and take it.
- Allow U-turns where a road ends or where routing needs them.
- If the game shows a rule on the road, cars must obey it.

## 3. Progression and money

What players say:

- The game never explains the money system.
- The rules for city happiness seem random.
- Progress gets slow at higher levels.

What Roadwright should do:

- Explain every number the player is judged by, in the game, when it first
  matters.
- Show why a building or a district is unhappy, and what would fix it.
- Keep each level's goal reachable at a steady pace.

## 4. Performance and bugs

What players say:

- The game freezes from time to time, and frames drop while building roads.
- It crashes when you add roads while the game is paused.

What Roadwright should do:

- Keep road edits cheap and smooth, even on a big map.
- Test editing while the game is paused.

## 5. Interface

What players say:

- There is no tool to move buildings.
- There is no way to scale the interface.
- Setting up a junction is clumsy, and players want finer control.

What Roadwright should do:

- Let the player move a building without bulldozing it.
- Let the player scale the interface.
- Make junction rules (lights, signs, priority) quick to set and easy to
  read.

## 6. Missing content

What players say:

- No tunnels, highways, buses, pedestrians or day and night.
- Undo was missing at launch. It came later in a patch.

What Roadwright should do:

- Keep undo and redo for every edit. Roadwright already has them.
- Plan highways, tunnels and public transport early, even if they come
  later.

## 7. Feels unfinished

Several reviewers say the game feels like an early-access game sold as a
full release. Roadwright should launch with the basics solid: a road tool
that feels good, traffic that never locks up, and clear goals.

## What players liked

The traffic management itself, and the tutorial.

## Sources

- [Steam reviews, top rated](https://steamcommunity.com/app/5185750/reviews/?browsefilter=toprated)
- [Steam discussions](https://steamcommunity.com/app/5185750/discussions/)
- [PCGame summary](https://www.pcgame.com/5185750/trafficity)
