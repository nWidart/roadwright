---
title: From a ghost road to a diverging diamond
date: 2026-12-21
platform: web
label: v0.7.0
summary: Preview a ramp, pick the height of the next stretch and line up a new kind of interchange with your motorway.
---

## Try a ramp behind the houses

Start a street on the ground, move the pointer past the last house and press **2**. Watch the far end of the road lift away from its shadow. You can see the slope, the width of the street and even the lane markings before you spend anything.

![A ghost road rises behind a row of houses. The preview reads Ground to level 1 over 90 metres.](../../images/ghost-ramp.webp)

That’s the ghost preview we introduced in v0.6.0. Try moving the pointer closer to the first point. If the ramp gets too steep, move it farther out to give the climb more room.

## Set the height of the next point

Once you’ve picked a road and placed the first point, the number keys choose where the next point lands. You can keep drawing with the same road type.

- **1** brings the road back to ground level.
- **2** takes it to Level 1, high enough to cross a ground road.
- **3** takes it to Level 2 for a crossing above another raised road.

For a simple overpass, press **2** and click just before the road you want to cross. Stay on Level 1 and click on the far side. Then press **1** and draw the ramp back down. **Page Up** and **Page Down** also move the next point one level at a time.

## Give the left turn its own way through

Now try the new **Diverging diamond** in v0.7.0. Open **Layouts**, pick the interchange and move it over a divided motorway. Look for **On highway** in the preview. If you’re placing it on open ground, drag to rotate it one degree at a time.

![A diverging diamond snapped to a motorway, with blue lines tracing the ramps and both crossovers.](../../images/diverging-diamond.webp)

Trace the street from the bottom of the picture. At the first X, traffic swaps sides. A driver turning left onto the motorway is now on the same side as the ramp and can turn straight onto it. Drivers heading across town swap back at the second X.

You can draw those crossovers by hand, too. We fixed a bug that let drivers make U-turns at crossovers and slip roads.

[Full web v0.7.0 release notes on GitHub](https://github.com/nWidart/roadwright/releases/tag/web-v0.7.0)
