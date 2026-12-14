# Vendored V8 fdlibm port

`ieee754.cc` is V8's adaptation of fdlibm, taken from
`https://raw.githubusercontent.com/v8/v8/12.4.254.21/src/base/ieee754.cc`
(SHA-256 of the unmodified upstream file:
`da01a54955911cfc550117988de91516c6f1aac343af28142dce619b433a67fc`).

V8 12.4 is the engine in Node.js 22, which runs the TypeScript reference
implementation and the parity corpus. Native code that must reproduce
TypeScript `Math.*` results bit-for-bit calls these routines through
`civic/jsmath/JsMath.hpp`, never the platform libm (glibc, the MSVC CRT and
Apple libm all return different last-bit results for `sin`, `cos`, `exp`,
`atan2`, `log1p` and `pow`).

## Local modifications

Only mechanical substitutions, so the file stays diffable against upstream:

- `#include "src/base/ieee754.h"` → `#include "v8_fdlibm_shim.h"`; the other
  `src/base/*` includes are removed.
- `namespace v8::base::ieee754` → `namespace civic::jsmath::fdlibm`.
- `V8_CC_MSVC` → `defined(_MSC_VER)`; `V8_INLINE` → `inline`;
  `V8_WARN_UNUSED_RESULT` is dropped from forward declarations.
- `base::bit_cast` → `std::bit_cast`; `base::Divide`,
  `NegateWithWraparound` and `SubWithWraparound` → equivalents in
  `v8_fdlibm_shim.h`.

`V8_USE_LIBM_TRIG_FUNCTIONS` must stay undefined so `sin`/`cos` are the fdlibm
implementations that Node.js 22 uses.

The file must be compiled without floating-point contraction (`-ffp-contract=off`
on GCC/Clang, `/fp:strict` on MSVC); see `cpp/CMakeLists.txt`.

## License

fdlibm: Copyright (C) 1993 by Sun Microsystems, Inc. Permission to use, copy,
modify, and distribute this software is freely granted, provided that this
notice is preserved. V8 modifications: Copyright 2016 the V8 project authors,
BSD-3-Clause (`LICENSE.v8`).
