# City sounds

Players can hear the part of the city that they look at. Sound is off until they choose Quiet, Medium or Loud under **Sound** in the panel of map layers. The browser keeps the choice, not the save.

**What there is to hear:**

| Sound          | Comes from                                                             |
| -------------- | ---------------------------------------------------------------------- |
| Traffic        | Cars, and buses, trucks and vehicles of services, which count double   |
| Trams          | Trams. Nobody hears the metro, which drives below the ground           |
| Building sites | Buildings under construction                                           |
| People         | Everybody who walks, on journeys and around homes and shops            |
| Rain           | Showers, when the surface is wetter than 60%, and storms. Snow is mute |
| Wind           | Storms                                                                 |
| Sirens         | Fire engines, ambulances and police cars on their way to a call        |

**How loud, and from where.** What is on the screen counts in full. Beyond its edge, sounds fade out, and at 0.6 of half a screen they are gone. The more there is of something, the louder it is, but never louder than a limit. It is louder when players look from nearby. What is on the left of the screen sounds more from the left. Vehicles that wait at a junction are quieter. Sirens stop where the vehicle arrives, and it drives home without one. Garbage trucks have none. Weather is the same everywhere. All of this goes for the flat map and for 3D.

**Kinds of sound.** Below the volume, players set how loud traffic (with trams and sirens), building sites, people and weather are: Off, Quiet, Medium or Full. This is a share of the volume of the game, so all of them are off while Sound is off. All start at Full. The browser remembers each choice.

**Captions.** With **Sound captions** in the same panel, a line above the tools says in words what can be heard, the loudest first, for example `Wind (loud) · Traffic (on the left)`. It works with and without sound, so players who cannot hear the city, or play in silence, know as much. What is too quiet to matter is left out, as is what players turned off below Kinds of sound. Captions change every 1.5 seconds at most, so that there is time to read them. Programs that read the screen aloud find the line but do not read each change. The browser remembers the choice.

**It is quiet** while the game is paused, while the menu is open, and while the page is hidden.

**How it works.** `engine/prism/game/src/sound/mod.rs` finds what makes sounds and mixes it into seven voices, five times each second. `Levels` there makes each kind as loud as players want it, and `captions.rs` next to it puts the same mix into words. There are never more than seven. `engine/prism/game/src/sound/synth.rs` makes a round of six seconds for each out of noise and tones, without recordings, so nothing has to be loaded or licensed. The end of each round leads into its start. `engine/prism/web/src/sound.rs` plays them with the Web Audio of the browser.

Browsers let a page make sounds only after a click or a key. If the choice is from an earlier visit, sounds start with the first of them. The game makes all seven rounds then, which takes a moment. In a browser without Web Audio, the choice goes back to Off.

**What it changes.** Nothing. Sounds only read the city, and saves know nothing of them.

**Not there yet.** There is no music. Trains to other cities and the sounds of single buildings are missing too.
