# Clear map colors

Many map layers go from red to green, which a lot of people cannot tell apart. With **Colors: Clear, with stripes** in the panel of map layers, they go from orange over pale yellow to blue instead, and the worst values get dark stripes. So no layer needs color alone.

**What it goes for.** All layers with a scale: services, homes, firms, congestion, speed and volume of traffic, bottlenecks, crowding, reliability and waits in transit, stop access and delays of freight. The legend says which color is worst, and does not name colors that are not there. Modes of transit keep their colors, as their lines also have different dashes. It works on the flat map and in 3D.

**Stripes** are on cells and streets whose value is in the worst third of its scale. Speed and freight delays have no fixed scale, so there it is the worst third of what is on the map. Volume, occupancy and tenure have none, as nothing about them is worst. Waits at stops have larger marks instead. In 3D, where buildings hide much of the ground, cells with stripes also get a dark frame.

**How the colors were chosen.** A test turns five steps of the scale into what people without red, green or blue cones see, after Machado, Oliveira and Fernandes (2009), and asks that any two of them still differ clearly. The usual colors do not pass it. People with color blindness have not tried them yet.

**Who owns it.** `Colors` in `engine/prism/game/src/scene/palette.rs` has the colors, the stripes and the words for the legend, and `charts.rs` draws with them. The browser keeps the choice for all cities. Saves and the simulation do not know about it.

**Not there yet.** Larger texts and panels, and more contrast in the panels themselves.
