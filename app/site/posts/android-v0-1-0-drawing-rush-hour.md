---
title: Drawing 3,000 vehicles at rush hour
date: 2026-12-21
platform: android
label: v0.1.0 · Build 2
summary: Zoom out and a car shrinks to a handful of pixels. We found that drawing those tiny cars one at a time was costing Android more work than we expected.
---

![A cloverleaf links two motorways between neighbourhoods on the Android map.](../../images/android-region.webp)

## A town without cars

One of our most useful tests for the first Android release was to stop drawing the traffic. The evening rush carried on in the simulation. On screen, the streets were empty.

The map took much less time to draw. With the whole town in view, we were asking Android to draw thousands of tiny vehicles one by one, even when you could barely tell a car from a van.

## Keep the brake lights

Now we put the little vehicle pictures on a single sheet and ask Android to draw them together in one go. Zoom in close enough to watch the brake lights come on and we still draw each vehicle individually.

![A closer view of cars following a long bend across the river on Android.](../../images/android-traffic.webp)

We tested an evening with 2,200 to 3,200 vehicles on a low-end Android emulator. At normal speed, with the whole town in view, the median time to draw a frame fell from **26.3 to about 20 milliseconds**. We haven’t measured that change on a physical phone yet.

## Saving during the evening rush

We found another reason traffic could pause. When an autosave was due, the simulation used to wait for the town to finish saving. Now it hands a snapshot to a background task and gets on with moving the cars. The game marks the town as saved once the file is on disk.

[Full Android v0.1.0 (build 2) release notes on GitHub](https://github.com/nWidart/roadwright/releases/tag/android-v0.1.0-b2)
