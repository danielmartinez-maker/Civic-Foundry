# Native World Foundation (W-series) and JavaScript numeric parity

**Status:** shadow. TypeScript remains the gameplay authority for every
domain listed here; the native code computes the same results for comparison
and does not commit gameplay facts (Gate A in `NATIVE_AUTHORITY_GATES.md`).

## Stacks

| Stack | TypeScript source                                                                                                                          | Native owner                                         |
| ----- | ------------------------------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------- |
| K011  | `src/simulation/core/SeededRandom.ts`                                                                                                      | `civic::SeededRandom`                                |
| K012  | `src/simulation/core/SimulationClock.ts`, `types.ts`                                                                                       | `civic::SimulationClock`, `civic/core/CoreTypes.hpp` |
| W001  | `src/world/geometry/*`, `src/world/geography/GeographyTypes.ts`                                                                            | `civic::world` geometry (`civic/world/geometry/`)    |
| W002  | `src/world/terrain/{TerrainTypes,SoilModel,TerrainField,TerrainGrid,TerrainGenerator}.ts`, `src/world/generation/WorldGenerationConfig.ts` | `civic::world` terrain (`civic/world/terrain/`)      |
| W003  | `src/world/hydrology/*`, `src/world/terrain/LegacyTerrainAdapter.ts`                                                                       | `civic::world` hydrology (`civic/world/hydrology/`)  |
| W004  | `src/world/geography/{AdministrativeBoundaryGenerator,GeographyHierarchy}.ts`                                                              | `civic::world` geography (`civic/world/geography/`)  |

Every TypeScript exception becomes a `Result` error carrying the identical
message. Ledger status for all of them is `shadow_complete` / `parity`.

## JavaScript-faithful numerics (`civic/jsmath/`)

The TypeScript reference runs on Node.js 22 (V8 12.4). Matching it bit for bit
requires reproducing V8, not the platform C library:

- `sin`, `cos`, `exp`, `atan2`, `log1p` and `pow` come from V8 12.4's fdlibm
  port, vendored unmodified except for mechanical shims in
  `cpp/third_party/v8-fdlibm/` (provenance and SHA-256 in its README). On
  200,000 random inputs it matched Node exactly, while glibc differed in the
  last bit for 48 (`log1p`) up to 38,309 (`atan2`) inputs. The MSVC CRT and
  Apple libm differ again, so platform `<cmath>` transcendentals must not be
  used in code that has to match TypeScript.
- `hypot` follows V8's scaled Kahan-summation builtin (glibc `hypot`
  disagreed on 39% of samples).
- `toFixed` implements the ECMAScript algorithm (exact decimal expansion, ties
  rounded up), unlike `printf`'s round-half-even, e.g. `0.0078125.toFixed(6)`
  is `"0.007813"`. `roundFixed(x, n)` is the `Number(x.toFixed(n))` idiom.
  It matched Node on 100,000 random cases.
- `toString`, `toInt32`/`toUint32`, `min`/`max` (NaN and signed-zero rules)
  and `round` follow their ECMAScript definitions.
- `localeCompare` reproduces ICU root collation (Node's default `en-US`) for
  ASCII: control characters ignorable, whitespace < punctuation < symbols <
  digits < letters, case as a tertiary difference with lowercase first. It
  matched Node on 200,000 random ASCII pairs.

Engine targets build with `-ffp-contract=off` (GCC/Clang) or `/fp:strict`
(MSVC); FMA contraction would otherwise change results on FMA-capable targets
such as ARM64.

## Parity fixtures

`scripts/cpp/native-parity-fixtures.mjs` runs the TypeScript implementation
and writes compact JSON to `cpp/tests/fixtures/parity/`; the GoogleTest suites
in `cpp/tests/jsmath/` and `cpp/tests/world/` replay the same inputs natively.

```bash
npm run cpp:fixtures:write   # regenerate after an intentional TypeScript change
npm run cpp:fixtures:check   # fails when fixtures no longer match TypeScript
```

`npm run test:cpp-native-fixtures` (part of `verify:fast`) runs the drift check
and asserts that generation is deterministic. Terrain and hydrology suites
regenerate their inputs natively from the same seeds through the production
`RandomStreamRegistry` stream names, so they cover the whole pipeline rather
than isolated functions. Suites were mutation-checked: replacing
`localeCompare` with byte order, changing a rounding precision or a soil
threshold, altering the D8 tie-break, or reordering the flood volume sum each
fail them. The geography corpus includes thin-spike "pin" roots because the
generator's 8% minimum-piece rule never binds for convex roots (any cut near
the centroid leaves at least 4/9 of a convex shape on each side); lowering the
threshold, reversing the centroid sort or dropping an overlap test fails it.

## Known divergences (DEFERRED)

These do not affect the fixture corpus; they are recorded so that no cutover
proceeds without a decision.

1. **Non-ASCII `localeCompare`.** Native ordering falls back to UTF-16 code
   units for strings with non-ASCII characters (`js::isLocaleCompareExact`
   reports this). Generated ids (`block:…`, `channel:000123`, `watershed:0001`)
   are ASCII.
2. **TypeScript ordering depends on the user's locale.** `localeCompare` with
   no locale argument uses the runtime's default locale, so in the Electron
   client entity, point and channel ordering in `GeometryIndex` and the
   primary-channel choice in `WatershedModel` can differ per user (for example under Lithuanian collation, where `y` sorts between `i` and
   `j`). This is a determinism defect in the
   TypeScript authority; the native port pins the Node/`en-US` behavior. A
   `CORRECTION` to an explicit ordinal or fixed-locale comparison should be
   decided before native authority.
3. **Electron vs Node math.** Production Electron 44 bundles Chromium
   152.0.7977.54, whose V8 (`8ec91943739d`) implements `sin`, `cos`, `exp`,
   `atan2`, `log1p` and `pow` with LLVM-libc's correctly rounded routines,
   while the parity oracle (Node 22, V8 12.4) uses fdlibm. Values quantized
   with `toFixed` (terrain samples, susceptibility, channel capacity) are
   robust to this, but unquantized values can differ in the last bit between
   the two TypeScript runtimes. The native port follows the Node oracle.
4. **Integer-typed inputs.** Native APIs take `std::int64_t` coordinates and
   dimensions where TypeScript accepts any number and rejects non-integers at
   run time. `WorldGenerationConfigInput` and `TerrainGrid::generate(seed)`
   keep `double` inputs because TypeScript gives them observable non-integer
   behavior.
5. **Scale limits.** TypeScript computes `Math.min(...array)` over terrain and
   hydrology fields, which throws `RangeError` on Node 22 somewhere between 100,000 and 200,000
   cells (a 400×400 world fails); native code has no such limit.
6. **Clock range.** `SimulationClock` ticks are `uint64` natively and stepping
   past `UINT64_MAX` is an error; TypeScript ticks lose integer precision past
   2^53.
7. **Generated geography can fail its own validation.** For concave roots
   (the fixture's L-shape, thin-spike and some star polygons),
   `generateAdministrativeHierarchy` clips with half-planes that can leave a
   child with a vertex outside its parent, so `new GeographyHierarchy(...)`
   rejects the generator's own output with `geography outside parent`. The
   native port reproduces both halves exactly (the fixture records the
   rejection). The default root is the rectangular world bounds, which
   never triggers it, but `ScenarioWorldDefinition.rootBoundary` accepts any
   polygon, so a concave scenario root can make `generateWorldComponents`
   throw unless the scenario also supplies `administrativeBoundaries`. No
   scenario in the repository does this today (only a test sets
   `rootBoundary`). A `CORRECTION` is needed before concave roots are
   supported.
8. **`trim()` and malformed UTF-8.** `GeographyHierarchy` treats ids made only
   of ECMAScript whitespace as empty, as `String.prototype.trim` does; a native
   id that is not valid UTF-8 is never considered blank.
