# Design

The desktop follows familiar conventions: a menu bar at the top, a dock at the bottom, window buttons on the left, and translucent surfaces. All artwork is original.

## Sizes

| Element             | Size                                   |
| ------------------- | -------------------------------------- |
| Menu bar            | 28 px high, 13 px text                 |
| Window corner       | 18 px                                  |
| Toolbar             | 52 px high                             |
| Sidebar             | 232 px wide, 32 px rows                |
| Window buttons      | 14 px, 23 px apart                     |
| Dock                | 76 px high, icons 60 px apart          |
| Desktop widget      | 165 px square, 24 px corner, 16 px gap |
| Control Center tile | 63 px high, 13 px gap                  |

## Glass

Glass is a tint over a blurred background, with a thin bright edge. The **Liquid glass** slider changes the tint. **Reduce glass** replaces every translucent surface with a solid one and removes all blur, which is the right choice without a graphics card.

## Motion

| Moment             | Effect                                      |
| ------------------ | ------------------------------------------- |
| Open a window      | Scale from 92%, 260 ms                      |
| Minimize           | Genie, 460 ms, or scale, 280 ms             |
| Mission Control    | Windows glide to a grid, 340 ms             |
| Panels and banners | Short spring                                |
| Dock               | Icons grow near the pointer, bounce on open |

**Reduce motion**, in the shell or in the system, turns all of it off.

## Words

Use short, plain sentences. Say what a button does. Never show a rating or a number as real when it is a sample.
