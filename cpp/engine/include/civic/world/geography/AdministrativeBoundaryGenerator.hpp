#pragma once

#include <vector>

#include <civic/core/Error.hpp>
#include <civic/core/SeededRandom.hpp>
#include <civic/world/geography/GeographyTypes.hpp>

namespace civic::world {

// Native counterpart of src/world/geography/AdministrativeBoundaryGenerator.ts (W004).
//
// Recursively splits `root` into districts, neighborhoods and blocks with
// half-plane cuts drawn from `rng`. Entities are emitted depth-first in the
// same order as TypeScript and `rng` advances identically. TypeScript
// exceptions become Result errors carrying the same message.
[[nodiscard]] Result<std::vector<GeographyEntity>> generateAdministrativeHierarchy(const Polygon2& root, SeededRandom& rng);

} // namespace civic::world
