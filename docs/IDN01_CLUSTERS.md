# Clusters of firms

Factories and warehouses of one trade that are near each other learn from each other and share suppliers. The city gets a name for something: steel, cars or food.

**What counts.** The trades are food, building materials, steel, machines, cars, warehouses and wholesale. Shops and hotels live from people nearby, so they form no clusters. Two firms of one trade help each other if they are less than 10 cells apart, and more so the closer they are. Three neighbors next door are as good as any number.

**What it does.**

- **More output:** a firm in the best cluster makes 15% more with the same workers. It needs more goods for that, and sells more.
- **New firms:** founders choose a trade by the workers whom they can find, and now also by the firms nearby. A good cluster also makes it more likely that they open at all. So clusters grow by themselves.
- **Risks:** a city with one large trade has more trucks in one place, and firms that look for the same workers.

**What players see.** The Economy panel lists the largest clusters. The Inspector says what a firm gains from its neighbors, and the map layer **Economy → Clusters** shows all of them.

**What players can do.** Zone industry in one place rather than in many small ones, and keep it when a firm there closes. A new road or park between firms costs distance.

**Who owns it.** Nobody keeps clusters: `engine/prism/city/src/economy/clusters.rs` finds them from the open firms each time. Saves have nothing new.

**Not there yet.** Workers who carry know-how from firm to firm, universities that help a trade, and clusters that lose their lead. The numbers are first guesses.
