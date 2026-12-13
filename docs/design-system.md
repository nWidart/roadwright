# Roadwright controls

The map is the main workspace. Use the same edges, type, colours and actions across tools so players can focus on the roads.

## Shared styles

The values live in [base.css](../app/src/base.css). Use [components.css](../app/src/components.css) for panel controls and keep map-specific styles with the feature.

| Use | Token or class | Purpose |
| --- | --- | --- |
| Map panel | `.card`, `--paper`, `--edge`, `--elevation` | Cream paper with a thin edge and one shadow |
| Group inside a panel | `--paper-dim`, `--stroke` | Separate related information without stacking shadows |
| Type | `--font-ui`, `--text-title`, `--text-small` | System type, 18 px panel headings, 13 px captions and tabular digits |
| Labels and details | `--ink`, `--muted` | Dark labels, quieter secondary information |
| Corners | `--radius-panel`, `--radius-control` | 12 px on surfaces and 7 px on controls |
| Spacing | `--space-1` through `--space-5` | 4 px increments for related items, groups and panel padding |
| Selection | `--sun`, `aria-pressed`, `aria-selected` | Yellow fill plus a dark outline on the active choice |
| Focus | `--focus`, `:focus-visible` | Dark amber edge around the control reached by keyboard |
| Feedback | `.ui-feedback`, `data-warning`, `--success` | Explain a warning in words and show a check beside completed goals |
| Menu rows | `.ui-menu-list`, `--menu-gap` | 12 px between choices, 16 px on the main menu and 8 px between shortcut rows |
| Compact buttons | `--control-height` | 36 px on desktop and 44 px for touch |

## Menus and keyboard control

Use a native `dialog.card.stats-window` for charts that need room for comparison. Centre it over the map, keep the controls together and let the charts stack on narrow screens.

Use native buttons, links, radio groups and dialogs. For a long list, give the dialog `.card.ui-menu` and start it with a `.ui-row` containing the title and close button. The heading stays in view while the choices scroll beneath it. Use the same spacing for the list of maps and the list of scenarios.

Keep selection and keyboard focus separate. Tab moves the amber edge. The yellow fill stays on the current choice. Give interactive parts of a drawing a name, a state and the same Enter and Space controls as a button. Restore focus if an edit redraws the drawing.

## Building a tool

- Put the tool in the bottom bar. Supply an icon, a visible label, a remappable shortcut and a Help entry. Keep the hit area when the label hides on phones.
- Start with one action on the map. Show what a click would do and keep the result editable until the player commits. A drag pans the map when the tool only needs a click.
- Use `.ui-row` for a heading with an action or a label with a value. Give every `.ui-icon` button an accessible name.
- Use `.ui-stepper` for small counts, `.ui-segments` for a short set of exclusive choices and a native select for a growing list. Use `button-group` for adjoining toolbar options.
- Keep the main action visible in `.ui-actions` as the list scrolls. Mark it with `.ui-primary`. Use `.ui-danger` and an explicit confirmation for deletion.
- Show a few live values with `.ui-metrics`. Label estimates and cumulative totals. Keep focus and scroll position stable as the numbers change. Use [renderPanel](../app/src/panel.ts) for live panels.
- Put the current road speed, lane count and level or mode in the caption. When a tool changes the shape of an existing road, describe the action instead. Announce a change once.
- Keep the Build deck on one line. The building image is 34 px in the deck and 30 px in the sandbox picker. Keep the whole card clickable. Bring the chosen item into view after a shortcut and keep the player's scroll position when a count changes.
- On narrow windows, leave space between the clock and the bottom sheet. Centre the selected object in that space. Make hover information available after a tap too.

The [bus planner](../app/src/transit/buses.ts) uses these patterns. Its teal route and numbered stops belong to the map. Yellow stays available for selected controls and moving bus markers.

## Checking a change

Exercise the keyboard and pointer, a long list, a disabled action, a refused edit and a live simulation. Check 320 and 390 px touch layouts, 1024, 1280 and 1440 px desktop widths, and the large interface setting. The [browser checks](../README.md) include desktop layout, tool and save tests.
