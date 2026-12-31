// `x` runs east, `y` north and `z` up. 1 is a cell of 30 meters.
struct Globals {
  view: mat4x4f,
  shadows: array<mat4x4f, 3>,
  eye: vec4f,        // w: seconds, for waves and clouds
  sun: vec4f,        // the way to it; w: how much night there is
  sun_color: vec4f,
  sky: vec4f,        // light from above
  horizon: vec4f,    // w: haze
  forward: vec4f, right: vec4f, up: vec4f, // of the camera; w of the first two: how wide it sees
  map: vec4f,        // columns and rows; z: whether cells have edges; w: the lowest ground
  spans: vec4f,      // half the width of each map of shadows; w: how high the ground gets
  day_star: vec4f,   // the way to the sun, also while it is below the horizon
};
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var shadow_map: texture_depth_2d_array;
@group(0) @binding(2) var shadow_near: sampler_comparison;
@group(0) @binding(3) var covers: texture_2d<u32>;
@group(0) @binding(4) var relief: texture_2d<f32>; // how wet, two for how high, forest
@group(0) @binding(5) var soft: sampler;
@group(0) @binding(6) var<uniform> dyes: array<vec4f, 256>;
@group(0) @binding(7) var layer: texture_2d<f32>;
@group(1) @binding(0) var<uniform> sun_view: mat4x4f;

// Covers of cells.
const FOREST = 1u; const ROCK = 2u; const WATER = 3u;
const LOCAL = 4u; const COLLECTOR = 5u; const ARTERIAL = 6u; const LOT = 7u;

// Ground that is far away is painted without what nobody could see there.
override is_near: bool = true;

fn hash(p: vec2f) -> f32 { var q = fract(vec3f(p.xyx) * 0.1031); q += dot(q, q.yzx + 33.33); return fract((q.x + q.y) * q.z); }
fn noise(p: vec2f) -> f32 {
  let i = floor(p); let f = fract(p); let u = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash(i), hash(i + vec2f(1, 0)), u.x), mix(hash(i + vec2f(0, 1)), hash(i + vec2f(1, 1)), u.x), u.y);
}
fn fbm(p: vec2f) -> f32 { return noise(p) * 0.5 + noise(p * 2.03 + 7.1) * 0.27 + noise(p * 4.1 + 3.7) * 0.15 + noise(p * 8.3 + 1.3) * 0.08; }

// `reach` is 1 for soft edges of shadows, or 0 where a single look is enough.
fn lit(at: vec3f, n: vec3f, reach: i32) -> f32 {
  for (var c = 0; c < 3; c++) {
    let texel = 2.0 * g.spans[c] / 2048.0;
    let p = g.shadows[c] * vec4f(at + n * texel * 3.0, 1.0);
    let uv = p.xy * vec2f(0.5, -0.5) + 0.5;
    if (all(uv > vec2f(0.004)) && all(uv < vec2f(0.996)) && p.z > 0.0 && p.z < 1.0) {
      var sum = 0.0;
      for (var y = -reach; y <= reach; y++) { for (var x = -reach; x <= reach; x++) {
        sum += textureSampleCompareLevel(shadow_map, shadow_near, uv + vec2f(f32(x), f32(y)) / 2048.0, c, p.z);
      } }
      return sum / f32((2 * reach + 1) * (2 * reach + 1));
    }
  }
  return 1.0;
}
// How much the sun is near the horizon, above or below it.
fn twilight() -> f32 { let h = (g.day_star.z + 0.03) / 0.2; return exp(-h * h); }
// The air without the sun and clouds, which also lies before what is far away.
fn air(d: vec3f, evening: f32) -> vec3f {
  let up = clamp(d.z, 0.0, 1.0); let s = max(dot(d, g.sun.xyz), 0.0);
  // Deeper blue than its light on the ground, which also comes from bright clouds.
  var c = mix(g.horizon.rgb, g.sky.rgb * vec3f(0.62, 0.82, 1.12), 1.0 - exp(-up * 4.2));
  c += g.sun_color.rgb * (pow(s, 48.0) * 0.1 + pow(s, 8.0) * 0.06);
  // Where the sun went, the horizon glows, and rose above it on the other side.
  let glow = twilight() * evening;
  if (glow > 0.01) {
    let side = 0.5 + 0.5 * dot(normalize(d.xy + vec2f(1e-5)), normalize(g.day_star.xy));
    c += vec3f(1.25, 0.42, 0.1) * glow * exp(-up * 9.0) * pow(side, 5.0);
    c += vec3f(0.42, 0.14, 0.2) * glow * exp(-up * 4.0) * (0.25 + 0.75 * side) * 0.45;
  }
  return c;
}
// Where a way meets the clouds.
fn at_clouds(d: vec3f) -> vec2f { return d.xy / (d.z + 0.1) * 1.3 + g.eye.w * vec2f(0.005, 0.002); }
fn cloudy(p: vec2f) -> f32 { return smoothstep(0.5, 0.7, fbm(p + 0.6 * noise(p * 0.7 + 3.0))); }
fn cloud_color(p: vec2f, d: vec3f, much: f32) -> vec3f {
  // Thicker toward the sun is darker here.
  let thick = fbm(p + normalize(g.sun.xy) * 0.16 + 0.6 * noise(p * 0.7 + 3.0));
  let light = clamp(1.25 - 1.5 * smoothstep(0.42, 0.85, thick), 0.0, 1.0);
  let s = max(dot(d, g.sun.xyz), 0.0);
  let side = 0.5 + 0.5 * dot(normalize(d.xy + vec2f(1e-5)), normalize(g.day_star.xy));
  return g.sky.rgb * 0.75 + g.horizon.rgb * 0.2 + g.sun_color.rgb * (0.1 + 0.27 * light + pow(s, 10.0) * (1.0 - much) * 0.5)
    + vec3f(1.1, 0.36, 0.2) * twilight() * light * side * side * 0.8;
}
// What water and windows mirror.
fn sky_at(d: vec3f) -> vec3f {
  let c = air(d, 1.0); if (d.z < 0.02) { return c; }
  let p = at_clouds(d); let much = cloudy(p) * smoothstep(0.02, 0.2, d.z);
  return mix(c, g.sky.rgb * 0.75 + g.horizon.rgb * 0.2 + g.sun_color.rgb * 0.28, much * 0.8);
}
// Clouds take some light from the ground below them, while the sun is high enough.
fn below_clouds(at: vec3f) -> f32 {
  if (g.day_star.z < 0.15) { return 1.0; }
  let p = (at.xy + g.sun.xy / g.sun.z * (12.0 - at.z)) * 0.045 + g.eye.w * vec2f(0.012, 0.005);
  let much = smoothstep(0.5, 0.72, noise(p) * 0.65 + noise(p * 2.3 + 5.0) * 0.35);
  return 1.0 - 0.42 * much * smoothstep(0.15, 0.4, g.day_star.z);
}
fn hazed(c: vec3f, at: vec3f) -> vec3f {
  let d = at - g.eye.xyz; let far = length(d);
  let h = 1.0 - exp(-far * g.horizon.w * exp(-max(at.z, 0.0) * 0.024));
  return mix(c, air(normalize(vec3f(d.xy, max(d.z, far * 0.04))), 0.3) * mix(1.0, 0.6, twilight()), clamp(h, 0.0, 0.93));
}
fn shown(c: vec3f) -> vec4f {
  let x = c * 0.6;
  let m = clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3f(0.0), vec3f(1.0));
  return vec4f(pow(m, vec3f(1.0 / 2.2)), 1.0);
}
fn is_beyond(cell: vec2i) -> bool { return any(cell < vec2i(0)) || any(cell >= vec2i(g.map.xy)); }
// Layers look the same in any light. What stands on a cell also has its color.
fn layered(c: vec4f, at: vec2f, much: f32) -> vec4f {
  let cell = vec2i(floor(vec2f(at.x + 0.5, 0.5 - at.y)));
  if (is_beyond(cell)) { return c; }
  let color = textureLoad(layer, clamp(cell, vec2i(0), vec2i(g.map.xy) - 1), 0);
  // Where the player is about to build stays easy to see.
  let share = color.a * select(1.0, 0.4, much < 1.0 && (cell_at(cell) & 160u) > 0u);
  let light = 0.45 + 0.9 * dot(c.rgb, vec3f(0.3, 0.59, 0.11));
  return vec4f(mix(c.rgb, color.rgb * mix(1.0, light, much), share), c.a);
}
fn shade(color: vec3f, n: vec3f, at: vec3f, rough: f32, shine: f32, cave: f32) -> vec3f {
  return shaded(color, n, at, rough, shine, cave, 1);
}
fn shaded(color: vec3f, n: vec3f, at: vec3f, rough: f32, shine: f32, cave: f32, reach: i32) -> vec3f {
  let v = normalize(g.eye.xyz - at); let l = g.sun.xyz; let h = normalize(v + l);
  let nl = max(dot(n, l), 0.0);
  var s = 0.0; if (nl > 0.0) { s = lit(at, n, reach) * below_clouds(at); }
  let power = 2.0 / (rough * rough * rough * rough + 0.0005);
  let spec = pow(max(dot(n, h), 0.0), power) * (power + 2.0) * 0.04 * shine;
  let ambient = mix(g.horizon.rgb * 0.32 + vec3f(0.05, 0.045, 0.035) * g.sun_color.g, g.sky.rgb, n.z * 0.5 + 0.5) * cave;
  return color * (g.sun_color.rgb * nl * s + ambient) + g.sun_color.rgb * spec * nl * s;
}


struct Corner {
  @location(0) at: vec4f, @location(1) normal: vec4f, @location(2) color: vec4f,
  @location(3) place: vec4f, @location(4) size: vec2f, @location(5) looks: vec2u,
};
struct Seen {
  @builtin(position) clip: vec4f,
  @location(0) at: vec3f, @location(1) normal: vec3f, @location(2) color: vec3f,
  @location(3) @interpolate(flat) finish: u32, @location(4) local: vec3f,
  @location(5) @interpolate(flat) seed: f32, @location(6) own_normal: vec3f,
  @location(7) @interpolate(flat) stand: vec2f,
};
fn turned(p: vec3f, by: f32) -> vec3f {
  let c = cos(by); let s = sin(by);
  return vec3f(p.x * c - p.y * s, p.x * s + p.y * c, p.z);
}
fn placed(v: Corner) -> vec3f { return turned(v.at.xyz * 4.0 * v.size.x, v.place.w) + v.place.xyz; }
fn linear(c: vec3f) -> vec3f { return pow(max(c, vec3f(0.0)), vec3f(2.2)); }
@vertex fn thing(v: Corner) -> Seen {
  var o: Seen; o.at = placed(v); o.clip = g.view * vec4f(o.at, 1.0);
  o.own_normal = v.normal.xyz; o.normal = turned(v.normal.xyz, v.place.w);
  let bits = u32(round(v.at.w * 32767.0)); o.finish = bits & 255u; let part = bits >> 8u;
  var c = v.color.rgb;
  if (part > 0u) {
    // The first color says that nothing changes. Others only keep how light the part is.
    let dye = (v.looks.x >> (8u * (part - 1u))) & 255u;
    if (dye > 0u) { c = dot(c, vec3f(0.3, 0.59, 0.11)) * dyes[dye].rgb; }
  }
  let tint = vec3f(f32((v.looks.y >> 16u) & 255u), f32((v.looks.y >> 8u) & 255u), f32(v.looks.y & 255u)) / 255.0;
  o.color = linear(c * tint);
  o.local = v.at.xyz * 4.0; o.seed = v.size.y; o.stand = v.place.xy; return o;
}
@vertex fn thing_shadow(v: Corner) -> @builtin(position) vec4f { return sun_view * vec4f(placed(v), 1.0); }
@fragment fn paint_thing(i: Seen) -> @location(0) vec4f {
  let n = normalize(i.normal); var c = i.color; var rough = 0.8; var shine = 0.25;
  let far = length(g.eye.xyz - i.at);
  // Rows of bricks and boards are only there while they are wider than a pixel.
  let near = 1.0 - smoothstep(4.0, 14.0, far);
  let along = select(i.local.x, i.local.y, abs(i.own_normal.x) > abs(i.own_normal.y));
  switch i.finish {
    case 1u: { rough = 0.4; shine = 0.6; }
    case 2u: { rough = 0.35; shine = 1.0; }
    case 5u: { c *= 1.0 - 0.16 * near * smoothstep(0.75, 1.0, fract(i.local.z * 75.0)); }
    case 6u: {
      let row = floor(i.local.z * 110.0); let b = vec2f(along * 45.0 + 0.5 * (row % 2.0), row);
      let edge = max(step(0.93, fract(b.x)), step(0.84, fract(i.local.z * 110.0)));
      c = mix(c, mix(c * (0.8 + 0.4 * hash(floor(b))), vec3f(0.42, 0.39, 0.35), edge * 0.55), near);
    }
    case 9u: { c *= (0.7 + 0.6 * fbm(i.at.xy * 9.0)) * turf(on_map(i.at), far); }
    default: {}
  }
  if (i.finish == 3u || i.finish == 4u) {
    let v = normalize(i.at - g.eye.xyz); let r = reflect(v, n);
    let f = 0.12 + 0.75 * pow(1.0 - max(dot(-v, n), 0.0), 4.0);
    var out = mix(shade(c * 0.45, n, i.at, 0.3, 0.3, 0.8), sky_at(vec3f(r.xy, abs(r.z))), f);
    if (i.finish == 3u) {
      let room = hash(floor(i.local.xy * 7.0 + 40.0) + floor(i.local.z * 7.5) * 17.0 + i.seed * 91.0);
      out += vec3f(1.5, 0.92, 0.42) * g.sun.w * step(0.62, room) * (0.35 + 0.5 * fract(room * 9.0));
    }
    return layered(shown(hazed(out, i.at)), i.stand, 1.0);
  }
  var out = shade(c, n, i.at, rough, shine, mix(0.5, 1.0, clamp(i.local.z * 5.0, 0.0, 1.0)));
  if (i.finish == 7u) { out += c * (0.3 + 2.5 * g.sun.w); }
  // Light shines through leaves.
  if (i.finish == 8u) { out += c * g.sun_color.rgb * max(dot(-n, g.sun.xyz), 0.0) * 0.25; }
  return layered(shown(hazed(out, i.at)), i.stand, 1.0);
}

struct Land {
  @builtin(position) clip: vec4f, @location(0) at: vec3f, @location(1) normal: vec3f,
  @location(2) wild: f32, // Beyond the map, above 0 how wet it is and below how much forest.
};
@vertex fn ground(@location(0) at: vec3f, @location(1) normal: vec4f) -> Land {
  var o: Land; o.at = at; o.normal = normal.xyz; o.wild = normal.w; o.clip = g.view * vec4f(at, 1.0); return o;
}
@vertex fn ground_shadow(@location(0) at: vec3f, @location(1) normal: vec4f) -> @builtin(position) vec4f {
  return sun_view * vec4f(at, 1.0);
}
// Columns and rows, with whole numbers at the corners of cells.
fn on_map(at: vec3f) -> vec2f { return vec2f(at.x + 0.5, 0.5 - at.y); }
// The lowest three bits are the cover, the next two the zone and the others marks.
fn cell_at(cell: vec2i) -> u32 { return textureLoad(covers, clamp(cell, vec2i(0), vec2i(g.map.xy) - 1), 0).r; }
fn cover_at(cell: vec2i) -> u32 { return cell_at(cell) & 7u; }
// Strong only while the player builds, as commercial zones would look like lakes.
fn zoned(c: vec3f, cell: u32) -> vec3f {
  let much = 0.13 + 0.29 * g.map.z;
  switch (cell >> 3u) & 3u {
    case 1u: { return mix(c, vec3f(0.087, 0.462, 0.133), much); }
    case 2u: { return mix(c, vec3f(0.067, 0.242, 0.68), much); }
    case 3u: { return mix(c, vec3f(0.604, 0.319, 0.061), much); }
    default: { return c; }
  }
}
// What the player does shines by itself, so that it can be seen at night, too.
fn marked(c: vec3f, cell: u32, p: vec2f, far: f32) -> vec3f {
  let f = abs(fract(p) - 0.5); let edge = 0.5 - max(f.x, f.y);
  let wide = far / 700.0;
  let line = 1.0 - smoothstep(0.02 + wide, 0.03 + 2.0 * wide, edge);
  let thin = 1.0 - smoothstep(0.004 + 0.4 * wide, 0.008 + wide, edge);
  var out = mix(c, vec3f(0.7, 0.75, 0.8) * (0.25 + 0.75 * (1.0 - g.sun.w)), thin * 0.3 * g.map.z * (1.0 - smoothstep(25.0, 70.0, far)));
  if ((cell & 32u) > 0u) { out = mix(mix(out, vec3f(0.95, 0.55, 0.11), 0.45), vec3f(1.6, 1.15, 0.45), line); }
  if ((cell & 128u) > 0u) { out = mix(mix(out, vec3f(0.95, 0.75, 0.35), 0.18), vec3f(1.5, 1.2, 0.6), line); }
  if ((cell & 64u) > 0u) { out = mix(mix(out, vec3f(1.0), 0.1), vec3f(1.8), line); }
  return out;
}
fn is_street(cell: vec2i) -> bool { let c = cover_at(cell); return c >= LOCAL && c <= ARTERIAL; }
// Streets that leave the map go straight on. Those along its edge do not.
fn is_road(cell: vec2i) -> bool {
  let rim = clamp(cell, vec2i(0), vec2i(g.map.xy) - 1); let out = cell - rim;
  if (out.x != 0 && out.y != 0) { return false; }
  return is_street(rim) && (all(out == vec2i(0)) || is_street(rim - sign(out)));
}
// The edge of the map shines a little, and clearly while the player builds.
fn edged(c: vec3f, p: vec2f, far: f32) -> vec3f {
  let q = max(-p, p - g.map.xy); let out = max(q.x, q.y); let wide = 0.02 + far / 900.0;
  let line = (1.0 - smoothstep(wide, 1.6 * wide, abs(out))) * step(min(q.x, q.y), wide);
  let dim = mix(c, vec3f(dot(c, vec3f(0.3, 0.59, 0.11))) * 0.75, 0.55 * g.map.z * step(0.0, out));
  return mix(dim, vec3f(0.95, 0.9, 0.75) * (0.3 + 0.7 * (1.0 - g.sun.w)), line * mix(0.18, 0.85, g.map.z));
}
fn relief_at(p: vec2f) -> vec4f { return textureSampleLevel(relief, soft, (p * 4.0 + 0.5) / (g.map.xy * 4.0 + 1.0), 0.0); }
fn height_of(it: vec4f) -> f32 { return g.map.w + (it.g * 65280.0 + it.b * 255.0) / 65535.0 * g.spans.w; }
// Banks are never quite smooth.
fn banked(wet: f32, p: vec2f) -> f32 {
  return wet + ((noise(p * 2.1 + 9.0) - 0.5) * 0.16 + (noise(p * 7.0) - 0.5) * 0.07) * smoothstep(0.0, 0.25, wet) * (1.0 - smoothstep(0.6, 0.9, wet));
}
// Every other cell of a street has a lamp. Its light reaches one cell far.
fn lamps(p: vec2f) -> vec3f {
  var sum = 0.12; let cell = floor(p);
  for (var y = -1.0; y <= 1.0; y += 1.0) { for (var x = -1.0; x <= 1.0; x += 1.0) {
    let at = cell + vec2f(x, y);
    if ((i32(at.x) + i32(at.y)) % 2 == 0 && is_road(vec2i(at))) {
      let d = length(p - at - 0.5); sum += max(1.2 / (1.0 + d * d * 9.0) - 0.12, 0.0);
    }
  } }
  // Beyond the map, the lamps soon end.
  let out = length(max(max(-p, p - g.map.xy), vec2f(0.0)));
  return vec3f(1.5, 0.95, 0.5) * g.sun.w * sum * (1.0 - smoothstep(6.0, 30.0, out));
}
fn road(i: Land, n: vec3f, p: vec2f, cell: vec2i, cover: u32, small: f32, fine: f32, far: f32) -> vec3f {
  let f = fract(p) - 0.5; let aa = far / 900.0 + 0.004;
  let e = is_road(cell + vec2i(1, 0)); let w = is_road(cell - vec2i(1, 0));
  let s = is_road(cell + vec2i(0, 1)); let u = is_road(cell - vec2i(0, 1));
  let runs_east = e || w; let is_crossing = runs_east && (s || u);
  let across = select(f.x, f.y, runs_east); let run = select(p.y, p.x, runs_east);
  let half = select(select(0.25, 0.3, cover == COLLECTOR), 0.4, cover == ARTERIAL);
  var edge = abs(across);
  if (is_crossing) {
    let q = abs(f); edge = 0.0;
    if (q.x > half && q.y > half) { edge = min(q.x, q.y); }
    if (!e && f.x > 0.0) { edge = max(edge, f.x); } if (!w && f.x < 0.0) { edge = max(edge, -f.x); }
    if (!s && f.y > 0.0) { edge = max(edge, f.y); } if (!u && f.y < 0.0) { edge = max(edge, -f.y); }
  }
  var c = vec3f(0.055, 0.056, 0.06) * (0.75 + 0.5 * small) + 0.02 * (fine - 0.5);
  if (is_near && far < 14.0) {
    // Small stones in the asphalt, tar in its cracks and places that were mended.
    let near = 1.0 - smoothstep(6.0, 14.0, far); let grain = 1.0 - smoothstep(1.0, 4.0, far);
    c *= 1.0 + grain * 0.7 * (noise(p * 420.0) - 0.5) + near * 0.3 * (noise(p * 60.0) - 0.5);
    c *= 1.0 - near * 0.35 * cracks(p * 2.6, 0.005) * smoothstep(0.45, 0.6, noise(p * 5.0 + 3.0));
    let block = floor(p * 2.5 + 0.13); let in_block = abs(fract(p * 2.5 + 0.13) - 0.5);
    let is_mended = hash(block + 5.0) > 0.93 && in_block.x < 0.36 && in_block.y < 0.28;
    c *= 1.0 - near * 0.25 * f32(is_mended);
  }
  var mark = 0.0;
  if (!is_crossing) {
    let dash = step(0.45, fract(run * 3.0));
    if (cover == ARTERIAL) {
      mark = 1.0 - smoothstep(0.008, 0.008 + aa, abs(abs(across) - 0.215));
      mark *= dash;
      // Grass between the lanes, but a wall of concrete on bridges.
      let is_deck = i.wild > 0.75; let middle = select(vec3f(0.08, 0.13, 0.04), vec3f(0.3, 0.29, 0.27), is_deck);
      let wide = select(0.045, 0.018, is_deck);
      c = mix(middle * (0.7 + 0.6 * small) * select(turf(p, far), 1.0, is_deck), c, smoothstep(wide, wide + 0.005 + aa, abs(across)));
    } else { mark = (1.0 - smoothstep(0.006, 0.006 + aa, abs(across))) * dash; }
  }
  c = mix(c, vec3f(0.75, 0.7, 0.55), mark * 0.8);
  let joint = max(step(0.95, fract(p.x * 8.0)), step(0.95, fract(p.y * 8.0))) * (1.0 - smoothstep(3.0, 10.0, far));
  let pavement = vec3f(0.36, 0.35, 0.33) * (0.85 + 0.3 * small) * (1.0 - 0.25 * joint);
  c = mix(c, pavement, smoothstep(half, half + aa, edge));
  c *= 1.0 - 0.45 * smoothstep(0.022, 0.0, abs(edge - half));
  return shade(c, n, i.at, 0.75, 0.3, 1.0) + c * lamps(p) * 3.0;
}
// Where a street crosses water, the ground is the bed of the river and the street is above it.
fn is_bridge(cell: vec2i) -> bool { return is_street(cell) && relief_at(vec2f(cell) + 0.5).r > 0.3; }
@fragment fn paint_bridge(i: Land) -> @location(0) vec4f {
  let n = normalize(i.normal); let p = on_map(i.at); let far = length(g.eye.xyz - i.at); let cell = vec2i(floor(p));
  let small = mix(fbm(p * 5.0), 0.5, smoothstep(80.0, 200.0, far)); let fine = mix(fbm(p * 31.0), 0.5, smoothstep(6.0, 30.0, far));
  if (i.wild > 0.75) {
    let is_out = is_beyond(cell); var code = cell_at(cell); if (is_out) { code &= 7u; }
    return layered(shown(hazed(edged(marked(road(i, n, p, cell, code & 7u, small, fine, far), code, p, far), p, far), i.at)), i.at.xy, 0.3);
  }
  // Concrete, and steel that is red or green.
  var c = vec3f(0.34, 0.33, 0.31) * (0.8 + 0.4 * small); var rough = 0.8;
  if (i.wild < -0.75) { c = vec3f(0.1, 0.2, 0.17); rough = 0.45; } else if (i.wild < -0.25) { c = vec3f(0.42, 0.075, 0.03); rough = 0.45; }
  c *= 0.85 + 0.3 * fine;
  return layered(shown(hazed(shade(c, n, i.at, rough, 0.4, 0.8) + c * lamps(p) * 1.2, i.at)), i.at.xy, 1.0);
}
// Blades of grass that lie among each other, painted. Fine ones only where they are seen.
fn turf(p: vec2f, far: f32) -> f32 {
  if (!is_near) { return 1.0; }
  let near = 1.0 - smoothstep(4.0, 14.0, far); if (near <= 0.0) { return 1.0; }
  let bent = p + 0.05 * vec2f(noise(p * 9.0), noise(p * 9.0 + 41.0));
  let long = noise(bent * vec2f(75.0, 190.0)) * noise(bent * vec2f(210.0, 60.0) + 13.0);
  var c = 0.5 + 1.7 * long;
  let nearer = 1.0 - smoothstep(1.0, 4.0, far);
  if (nearer > 0.0) { c *= mix(1.0, 0.6 + 0.8 * noise(bent * vec2f(330.0, 520.0)), nearer); }
  return mix(1.0, c, near);
}
// Stones beside each other: how far their middle is, and a number for each.
fn pebbles(p: vec2f) -> vec2f {
  let i = floor(p); let f = p - i; var best = vec2f(9.0, 0.0);
  for (var y = -1.0; y <= 1.0; y += 1.0) { for (var x = -1.0; x <= 1.0; x += 1.0) {
    let c = i + vec2f(x, y); let d = length(vec2f(x, y) + 0.2 + 0.6 * vec2f(hash(c), hash(c + 37.0)) - f);
    if (d < best.x) { best = vec2f(d, hash(c + 71.0)); }
  } }
  return best;
}
fn shingle(p: vec2f, far: f32) -> f32 {
  if (!is_near) { return 1.0; }
  let near = 1.0 - smoothstep(3.0, 10.0, far); if (near <= 0.0) { return 1.0; }
  let bent = p + 0.02 * vec2f(noise(p * 20.0), noise(p * 20.0 + 9.0));
  let a = pebbles(bent * 70.0); var c = (0.6 + 0.75 * a.y) * smoothstep(0.75, 0.3, a.x);
  let b = pebbles(bent * 190.0 + 5.0); c = max(c, (0.35 + 0.5 * b.y) * smoothstep(0.8, 0.35, b.x));
  return mix(1.0, 0.3 + c, near);
}
// The same from all sides, so that nothing is stretched on cliffs.
fn around(at: vec3f, n: vec3f) -> f32 {
  let much = n * n;
  return noise(at.yz) * much.x + noise(at.xz + 17.0) * much.y + noise(at.xy + 31.0) * much.z;
}
// Thin and dark, in some places only.
fn cracks(p: vec2f, wide: f32) -> f32 {
  return smoothstep(wide, wide * 0.3, abs(fbm(p) - 0.5)) * smoothstep(0.5, 0.65, noise(p * 0.37 + 19.0));
}
// The colors of open ground, which grass on it has, too.
fn meadow(big: f32, mid: f32, steep: f32, z: f32) -> vec3f {
  let green = mix(vec3f(0.085, 0.135, 0.035), vec3f(0.19, 0.2, 0.065), smoothstep(0.3, 0.7, big * 0.6 + mid * 0.4));
  let scrub = mix(vec3f(0.17, 0.15, 0.075), vec3f(0.1, 0.115, 0.045), mid);
  let c = mix(green, scrub, smoothstep(0.12, 0.3, steep + (mid - 0.5) * 0.12));
  return mix(c, scrub * 0.95 + 0.03, smoothstep(13.0, 30.0, z + (big - 0.5) * 15.0));
}
@fragment fn paint_ground(i: Land) -> @location(0) vec4f {
  var n = normalize(i.normal); let p = on_map(i.at); let far = length(g.eye.xyz - i.at);
  let steep = 1.0 - n.z; let cell = vec2i(floor(p)); let is_out = is_beyond(cell);
  var code = cell_at(cell); if (is_out) { code = select(0u, code & 7u, is_road(cell) && i.wild < 0.15); }
  var cover = code & 7u; if (!is_out && is_bridge(cell)) { cover = WATER; }
  // Far away, all that is smaller than a pixel would only flicker, and take time.
  var big = 0.5; if (far < 3000.0) { big = mix(fbm(p * 0.14), 0.5, smoothstep(900.0, 3000.0, far)); }
  var mid = 0.5; if (far < 700.0) { mid = mix(fbm(p * 1.1 + 11.0), 0.5, smoothstep(200.0, 700.0, far)); }
  var small = 0.5; if (far < 200.0) { small = mix(fbm(p * 5.0), 0.5, smoothstep(80.0, 200.0, far)); }
  var fine = 0.5; if (far < 30.0) { fine = mix(fbm(p * 31.0), 0.5, smoothstep(6.0, 30.0, far)); }
  if (cover >= LOCAL && cover <= ARTERIAL) {
    return layered(shown(hazed(edged(marked(road(i, n, p, cell, cover, small, fine, far), code, p, far), p, far), i.at)), i.at.xy, 0.3);
  }
  // Fine relief that the triangles are too large for.
  let bump = mix(0.5, 1.6, smoothstep(0.1, 0.4, steep)) * (1.0 - smoothstep(30.0, 130.0, far));
  if (far < 130.0) {
    let e = 0.06; let base = fbm(p * 1.7) + 0.35 * small;
    let dx = fbm((p + vec2f(e, 0.0)) * 1.7) + 0.35 * fbm((p + vec2f(e, 0.0)) * 5.0) - base;
    let dy = fbm((p + vec2f(0.0, e)) * 1.7) + 0.35 * fbm((p + vec2f(0.0, e)) * 5.0) - base;
    n = normalize(n + vec3f(-dx, dy, 0.0) / e * 0.16 * bump);
  }
  var water = relief_at(p).r; if (is_out) { water = max(i.wild, 0.0); }
  water = banked(water, p);
  let bands = mix(mid, 0.5 + 0.5 * sin(i.at.z * 9.0 + mid * 5.0 + small), 1.0 - smoothstep(12.0, 35.0, far));
  var stone = mix(vec3f(0.13, 0.115, 0.1), vec3f(0.27, 0.25, 0.225), 0.55 * small + 0.45 * bands) * (0.7 + 0.6 * fine);
  let gravel = mix(vec3f(0.3, 0.27, 0.22), vec3f(0.42, 0.39, 0.33), fine) * (0.8 + 0.4 * small);
  var c = meadow(big, mid, steep, i.at.z);
  // The floor of a forest has no straight edges.
  var bent = p;
  if (far < 200.0) { bent += (vec2f(fbm(p * 1.9 + 5.0), fbm(p * 1.9 + 17.0)) - 0.5) * 1.6; }
  let shade_of_trees = smoothstep(0.62, 0.3, length(fract(bent) - 0.5));
  if (is_out) {
    let woods = smoothstep(0.25, 0.75, -i.wild + (mid - 0.5) * 0.5);
    c = mix(c, vec3f(0.07, 0.085, 0.03), 0.6 * shade_of_trees * woods);
    // Where no trees stand any more, the ground has the color of their leaves.
    let q = max(max(-p, p - g.map.xy), vec2f(0.0));
    c = mix(c, vec3f(0.028, 0.05, 0.016) * (0.7 + 0.6 * small), 0.85 * woods * smoothstep(12.0, 28.0, length(q)));
  } else if (cover_at(vec2i(floor(bent))) == FOREST) { c = mix(c, vec3f(0.07, 0.085, 0.03), 0.6 * shade_of_trees); }
  c *= (0.72 + 0.56 * fine) * mix(turf(p, far), 0.72, 0.5 * (1.0 - smoothstep(1.5, 6.0, far)));
  if (is_near && far < 14.0) {
    let near = 1.0 - smoothstep(6.0, 14.0, far); let own = normalize(i.normal);
    stone *= mix(1.0, (0.45 + 1.1 * around(i.at * 14.0, own)) * (0.65 + 0.7 * around(i.at * 47.0, own)), near);
    let nearer = 1.0 - smoothstep(2.0, 7.0, far);
    if (nearer > 0.0) { stone *= mix(1.0, (0.5 + around(i.at * 150.0, own)) * (0.6 + 0.8 * around(i.at * 430.0, own)), nearer); }
  }
  c = mix(c, stone, smoothstep(0.17, 0.27, steep + (small - 0.5) * 0.12 + (mid - 0.5) * 0.08));
  let snow = smoothstep(33.0, 38.0, i.at.z + (mid - 0.5) * 8.0 - steep * 12.0);
  c = mix(c, vec3f(0.78, 0.82, 0.88), snow * smoothstep(0.42, 0.25, steep + (small - 0.5) * 0.2));
  let shore = smoothstep(0.2, 0.38, water + (small - 0.5) * 0.22 + (mid - 0.5) * 0.12) * (1.0 - snow);
  // Dark where waves reach, and under water with stones and weeds.
  let bank = gravel * shingle(p, far) * vec3f(0.92, 0.8, 0.62) * mix(0.8, 0.45, smoothstep(0.3, 0.42, water));
  c = mix(c, mix(bank, vec3f(0.05, 0.06, 0.03), 0.6 * smoothstep(0.45, 0.8, water) * smoothstep(0.4, 0.6, mid)), shore);
  if (cover == LOT) { c = mix(vec3f(0.1, 0.16, 0.045), vec3f(0.15, 0.19, 0.06), small) * (0.7 + 0.6 * fine) * turf(p, far); }
  c = zoned(c, code);
  return layered(shown(hazed(edged(marked(shade(c, n, i.at, 0.85, 0.12, 1.0), code, p, far), p, far), i.at)), i.at.xy, 0.3);
}
// How steep noise is, to the east and to the south.
fn slope(p: vec2f) -> vec2f {
  let i = floor(p); let f = fract(p); let u = f * f * (3.0 - 2.0 * f); let du = 6.0 * f * (1.0 - f);
  let a = hash(i); let b = hash(i + vec2f(1, 0)); let c = hash(i + vec2f(0, 1)); let d = hash(i + vec2f(1, 1));
  return du * vec2f(mix(b - a, d - c, u.y), mix(c - a, d - b, u.x));
}
// What stands in the way of a mirrored view: its color, and how surely it is there.
fn mirrored(start: vec3f, r: vec3f) -> vec4f {
  var step = 0.12; var gone = 0.1;
  for (var k = 0; k < 17; k++) {
    // The land beyond the map is much like that at its edge.
    let q = start + r * gone; let p = clamp(on_map(q), vec2f(0.0), g.map.xy);
    if (q.z > g.map.w + g.spans.w + 0.3) { break; }
    let it = relief_at(p); let woods = it.a * (0.1 + 0.22 * noise(p * 3.0)); let over = height_of(it) + woods - q.z;
    if (over > 0.0) {
      let e = 0.5; let up = height_of(it);
      let n = normalize(vec3f(up - height_of(relief_at(p + vec2f(e, 0.0))), height_of(relief_at(p + vec2f(0.0, e))) - up, e));
      var c = mix(vec3f(0.11, 0.14, 0.045), vec3f(0.2, 0.185, 0.165), smoothstep(0.12, 0.35, 1.0 - n.z));
      c = mix(c, vec3f(0.035, 0.06, 0.02), smoothstep(0.0, 0.05, woods - max(over - 0.05, 0.0)) * it.a);
      c *= g.sun_color.rgb * max(dot(n, g.sun.xyz), 0.0) + g.sky.rgb;
      return vec4f(hazed(c, q), smoothstep(0.0, step * 0.2, over));
    }
    gone += step; step *= 1.4;
  }
  return vec4f(0.0);
}
@fragment fn paint_water(i: Land) -> @location(0) vec4f {
  let p = on_map(i.at); let t = g.eye.w; let far = length(g.eye.xyz - i.at);
  let is_out = is_beyond(vec2i(floor(p))); var water = relief_at(p).r; if (is_out) { water = max(i.wild, 0.0); }
  water = banked(water, p);
  let shown_water = smoothstep(0.4, 0.4 + max(0.05, min(far * 0.002, 0.15)), water);
  if (shown_water <= 0.0) { discard; }
  // Three sizes of waves. Each is gone where it would be smaller than a pixel.
  let near = 1.0 - smoothstep(4.0, 16.0, far); let middle = 1.0 - smoothstep(12.0, 50.0, far); let wide = 1.0 - smoothstep(40.0, 160.0, far);
  var tilt = slope(p * 2.2 + vec2f(t * 0.24, t * 0.11)) * 0.035 * wide;
  if (middle > 0.0) { tilt += (slope(p * 7.0 + vec2f(-t * 0.5, t * 0.42)) + slope(p.yx * 9.0 + vec2f(t * 0.6, t * 0.3)).yx) * 0.032 * middle; }
  if (near > 0.0) { tilt += (slope(p * 27.0 + vec2f(t * 1.3, -t * 0.9)) + slope(p.yx * 35.0 - vec2f(t * 1.1, t * 1.4)).yx) * 0.03 * near; }
  tilt *= 0.45 + 0.55 * smoothstep(0.45, 0.8, water);
  let n = normalize(vec3f(-tilt.x, tilt.y, 1.0)); let v = normalize(i.at - g.eye.xyz);
  var r = reflect(v, n); r.z = abs(r.z) + 0.01;
  let f = 0.025 + 0.975 * pow(1.0 - max(dot(-v, n), 0.0), 5.0);
  let s = lit(i.at, vec3f(0.0, 0.0, 1.0), 1) * below_clouds(i.at);
  // The longer the way through it, the less one sees of the bed.
  let deep = smoothstep(0.38, 1.0, water); let murk = 1.0 - exp(-deep * deep * 2.2 / max(-v.z, 0.25));
  let cloudy_water = 0.85 + 0.3 * noise(p * 0.9 + t * 0.03);
  let body = mix(vec3f(0.05, 0.15, 0.115), vec3f(0.012, 0.062, 0.075), deep) * cloudy_water * (g.sky.rgb * 1.1 + g.sun_color.rgb * 0.4 * s * max(g.sun.z, 0.0));
  var mirror = sky_at(r);
  if (!is_out && f > 0.03) {
    let calm = normalize(vec3f(-tilt.x * 0.4, tilt.y * 0.4, 1.0)); var q = reflect(v, calm); q.z = abs(q.z) + 0.005;
    let hill = mirrored(i.at, normalize(q)); mirror = mix(mirror, hill.rgb, hill.a);
  }
  // Waves that are too small to be seen still spread the light of the sun.
  let h = normalize(normalize(g.sun.xyz) - v); let rough = mix(0.004, 0.02, smoothstep(5.0, 60.0, far));
  let nh = max(dot(n, h), 0.0); let below = nh * nh * (rough - 1.0) + 1.0;
  let sparkle = min(rough / (3.14 * below * below) * 0.25, 14.0) * (0.02 + f) * s;
  // Waves run up the banks and leave a thin line there.
  let lap = 0.03 * sin(t * 0.8 + noise(p * 1.7) * 9.0);
  let foam = (1.0 - smoothstep(0.02, 0.12, abs(water - 0.5 - lap))) * smoothstep(0.42, 0.68, noise(p * 13.0 + vec2f(t * 0.25, 0.0))) * (1.0 - smoothstep(10.0, 45.0, far));
  // Mixed with the bed behind it: what is mirrored must not grow weaker by that.
  let cover = clamp(max(max(murk, f), foam * 0.85), 0.05, 1.0);
  var c = body * murk * (1.0 - f) + mirror * f + g.sun_color.rgb * sparkle;
  c = mix(c / cover, vec3f(0.55) * (g.sky.rgb + g.sun_color.rgb * s * 0.5), foam * 0.85);
  if (!is_out) { c = marked(c, cell_at(vec2i(floor(p))), p, far); }
  c = edged(c, p, far);
  return layered(vec4f(shown(hazed(c, i.at)).rgb, cover * shown_water), i.at.xy, 0.3);
}

struct Line { @builtin(position) clip: vec4f, @location(0) color: vec4f };
@vertex fn line(@location(0) at: vec3f, @location(1) color: vec4f) -> Line {
  // Nearer to the camera, as the ground far away is coarser and may be a little higher.
  var o: Line; o.color = color; o.clip = g.view * vec4f(mix(at, g.eye.xyz, 0.006), 1.0); return o;
}
@fragment fn paint_line(i: Line) -> @location(0) vec4f { return i.color; }
// Behind buildings and hills, so that nothing is lost.
@fragment fn paint_hidden_line(i: Line) -> @location(0) vec4f { return vec4f(i.color.rgb, i.color.a * 0.35); }

struct Sky { @builtin(position) clip: vec4f, @location(0) uv: vec2f };
@vertex fn sky(@builtin(vertex_index) k: u32) -> Sky {
  var o: Sky; let p = vec2f(f32((k << 1u) & 2u), f32(k & 2u)) * 2.0 - 1.0; o.uv = p; o.clip = vec4f(p, 0.0, 1.0); return o;
}
@fragment fn paint_sky(i: Sky) -> @location(0) vec4f {
  let d = normalize(g.forward.xyz + g.right.xyz * i.uv.x * g.forward.w + g.up.xyz * i.uv.y * g.right.w);
  var c = air(d, 1.0); let dark = 1.0 - smoothstep(-0.25, -0.02, g.day_star.z);
  let pixel = length(fwidth(d));
  // The sun, and its light in the air around it.
  let s = dot(d, g.day_star.xyz); let off = acos(clamp(s, -1.0, 1.0));
  let red = mix(vec3f(1.0, 0.42, 0.14), vec3f(1.0, 0.93, 0.8), smoothstep(0.0, 0.45, g.day_star.z));
  var star_light = red * (1.0 - dark) * (14.0 * (1.0 - smoothstep(0.017 - pixel, 0.017 + pixel, off)) + 0.7 * exp(-off * 22.0) + 0.16 * exp(-off * 5.0));
  if (dark > 0.0) {
    let m = g.sun.xyz; let away = d - m * dot(d, m); let m_right = normalize(cross(vec3f(0.0, 0.0, 1.0), m));
    let q = vec2f(dot(away, m_right), dot(away, cross(m, m_right))) / 0.022; let rim = length(q);
    if (dot(d, m) > 0.0) {
      let disc = 1.0 - smoothstep(1.0 - pixel / 0.022, 1.0 + pixel / 0.022, rim);
      // Some of it is not lit, and it has dark plains.
      let part = smoothstep(-0.12, 0.2, dot(vec3f(q, sqrt(max(1.0 - rim * rim, 0.0))), normalize(vec3f(0.75, 0.2, 0.6))));
      star_light += dark * vec3f(0.95, 0.97, 1.0) * (disc * part * (1.15 - 0.6 * smoothstep(0.4, 0.65, fbm(q * 1.6 + 20.0))) + 0.05 * exp(-rim * 0.16));
      c *= 1.0 - disc * dark * 0.5;
    }
    // Round stars, a few of them bright.
    let at = d.xy / (max(d.z, 0.0) + 1.0) * 90.0; let cell = floor(at);
    let much = hash(cell + 40.0);
    if (d.z > 0.0 && much > 0.72 && rim > 1.0) {
      let middle = 0.2 + 0.6 * vec2f(hash(cell), hash(cell + 17.0)); let size = max(0.045 * (0.5 + much), pixel * 65.0);
      let shine = pow((much - 0.72) / 0.28, 5.0) * 1.6 + 0.12;
      let flicker = 0.8 + 0.2 * sin(g.eye.w * (1.0 + 2.0 * hash(cell + 3.0)) + much * 90.0);
      let tint = mix(vec3f(0.75, 0.85, 1.0), vec3f(1.0, 0.86, 0.7), hash(cell + 9.0));
      star_light += tint * dark * shine * flicker * (1.0 - smoothstep(size * 0.3, size, length(at - cell - middle))) * smoothstep(0.0, 0.2, d.z);
    }
  }
  var much = 0.0;
  if (d.z > 0.01) {
    let p = at_clouds(d); much = cloudy(p) * smoothstep(0.01, 0.16, d.z) * 0.94;
    if (much > 0.0) { c = mix(c, cloud_color(p, d, much), much); }
  }
  return shown(c + star_light * (1.0 - much));
}

struct Patch {
  @location(0) cell: vec4i, // z: how many corners a blade has
  @location(1) a: vec4f, @location(2) b: vec4f, @location(3) c: vec4f, @location(4) d: vec4f,
  @location(5) e: vec4f, @location(6) f: vec4f, @location(7) g: vec4f, // Last, a floor without grass.
  @location(8) wild: vec4f, // At the corners, as for the ground beyond the map.
};
struct Blade {
  @builtin(position) clip: vec4f, @location(0) at: vec3f, @location(1) normal: vec3f, @location(2) color: vec3f,
  @location(3) @interpolate(flat) root: vec2f,
};
// Tufts of six blades. Those that come first are spread as evenly as all, so that fewer are
// drawn farther away. There, blades are wider instead.
@vertex fn blade(@builtin(vertex_index) index: u32, i: Patch) -> Blade {
  var o: Blade; o.clip = vec4f(0.0, 0.0, 2.0, 1.0);
  let corners = u32(i.cell.z); let number = index / corners; let corner = index % corners; let tuft = number / 6u;
  let base = vec2f(i.cell.xy); let own = vec2f(hash(base + 0.3), hash(base + 7.7));
  let one = vec2f(f32(number), f32(tuft)) + own.yx * 91.0;
  let r = vec4f(hash(one + 0.7), hash(one + 3.1), hash(one * 1.3 + 5.9), hash(one * 1.7 + 11.3));
  let kind = hash(vec2f(f32(tuft) * 1.37, own.x * 77.0));
  let turn = r.x * 6.2832; let way = vec2f(cos(turn), sin(turn));
  let q = fract(vec2f(f32(tuft + 1u)) * vec2f(0.7548777, 0.5698403) + own) + way * r.y * 0.022; let p = base + q;
  // On the triangles of the ground.
  let heights = array<vec4f, 7>(i.a, i.b, i.c, i.d, i.e, i.f, i.g);
  let step = clamp(floor(q * 4.0), vec2f(0.0), vec2f(3.0)); let s = q * 4.0 - step;
  let first = u32(step.y) * 5u + u32(step.x);
  let ends = vec4u(first, first + 1u, first + 5u, first + 6u);
  let z = vec4f(heights[ends.x / 4u][ends.x % 4u], heights[ends.y / 4u][ends.y % 4u], heights[ends.z / 4u][ends.z % 4u], heights[ends.w / 4u][ends.w % 4u]);
  let up = select(z.w + (z.z - z.w) * (1.0 - s.x) + (z.y - z.w) * (1.0 - s.y), z.x + (z.y - z.x) * s.x + (z.z - z.x) * s.y, s.x + s.y <= 1.0);
  let n = normalize(vec3f((z.x - z.y + z.z - z.w) * 2.0, (z.z - z.x + z.w - z.y) * 2.0, 1.0)); let steep = 1.0 - n.z;
  let root = vec3f(p.x - 0.5, 0.5 - p.y, up); let away = g.eye.xyz - root; let far = length(away);
  // What is there.
  let cell = vec2i(floor(p)); let is_out = is_beyond(cell); var cover = 0u; var wet = 0.0; var forest = 0.0;
  if (is_out) {
    let wild = mix(mix(i.wild.x, i.wild.y, q.x), mix(i.wild.z, i.wild.w, q.x), q.y);
    wet = max(wild, 0.0); forest = max(-wild, 0.0); if (is_road(cell)) { return o; }
  } else {
    cover = cover_at(cell); wet = relief_at(p).r; forest = f32(cover == FOREST);
    if (cover == ROCK || cover == WATER || cover >= LOCAL) { return o; }
    if (all(abs(root.xy - i.g.yz) < vec2f(i.g.w))) { return o; }
  }
  let share = 1.0 / (1.0 + far * far / 4.0);
  var grown = clamp((share - (f32(tuft) + 0.5) / 2000.0) / (share * 0.3), 0.0, 1.0) * (1.0 - smoothstep(6.0, 10.0, far));
  let mid = fbm(p * 1.1 + 11.0); let big = fbm(p * 0.14);
  let wild = noise(p * 2.7 + 31.0);
  grown *= smoothstep(0.24, 0.13, steep + (r.z - 0.5) * 0.1) * smoothstep(0.28, 0.12, banked(wet, p) + (r.w - 0.5) * 0.1) * smoothstep(33.0, 20.0, root.z);
  var tall = mix(0.012, 0.034, smoothstep(0.25, 0.75, wild)) * (0.55 + 0.75 * r.z) * mix(1.0, 0.5, forest);
  tall *= grown; if (tall < 0.0008) { return o; }
  // Meadows have flowers in some places.
  let is_flower = number % 6u == 0u && kind > mix(0.985, 0.75, smoothstep(0.5, 0.75, noise(p * 0.8 + 57.0))) && forest < 0.5;
  // The wind goes over the land in waves.
  let gust = noise(p * 0.55 - g.eye.w * vec2f(0.5, 0.16)); let quiver = sin(g.eye.w * (2.2 + 1.5 * r.w) + r.x * 6.0 + p.x * 9.0);
  let bend = way * vec2f(1.0, -1.0) * (0.25 + 0.5 * r.y) + vec2f(0.95, -0.3) * (0.15 + 0.75 * gust + 0.12 * quiver);
  // Nearly across the picture, so that few blades are too thin to see.
  let lean = (r.w - 0.5) * 1.8; let face = normalize(vec2f(-away.y, away.x) + vec2f(1e-5)); let c = cos(lean); let d = sin(lean);
  let side = vec3f(face.x * c - face.y * d, face.x * d + face.y * c, 0.0);
  var wide = 0.0017 * (0.7 + 0.6 * r.y) / sqrt(share);
  var high = 0.0; var beside = 0.0; var above = 0.0; let is_near = corners == 9u;
  if (is_near && !is_flower) {
    let highs = array<f32, 9>(0.0, 0.0, 0.55, 0.0, 0.55, 0.55, 0.55, 0.55, 1.0);
    let sides = array<f32, 9>(-1.0, 1.0, -0.75, 1.0, 0.75, -0.75, -0.75, 0.75, 0.0);
    high = highs[corner]; beside = sides[corner];
  } else if (is_near && corner < 3u) { beside = (f32(corner) - 1.0) * 0.5; high = f32(corner == 1u); }
  else if (is_flower) {
    // A head on a stem, or all that one sees of it.
    let heads = array<vec2f, 6>(vec2f(-1, 0), vec2f(0, -1), vec2f(1, 0), vec2f(-1, 0), vec2f(1, 0), vec2f(0, 1));
    let head = heads[corner % 3u + select(0u, 3u, corner >= 6u)];
    let size = 0.0048 * (0.7 + 0.6 * r.y) * sqrt(1.0 + far * far / 40.0) * grown; high = 1.0; above = head.y * size * 0.8; beside = head.x * size / wide;
  } else { beside = f32(corner) - 1.0; high = f32(corner == 1u); }
  if (is_flower) { tall *= 1.15; }
  let to = bend * tall * high * high;
  o.at = root + vec3f(to, tall * high * (1.0 - 0.25 * high * dot(bend, bend)) + above - 0.0006) + side * beside * wide * grown;
  o.clip = g.view * vec4f(o.at, 1.0); o.root = root.xy;
  o.normal = normalize(n + vec3f(bend * 0.35 * high, 0.0) + side * beside * 0.25 * f32(is_near));
  var color = meadow(big, mid, steep, root.z);
  color = mix(color, vec3f(0.07, 0.085, 0.03), 0.4 * forest);
  if (kind < 0.07) { color = mix(color, vec3f(0.3, 0.25, 0.11), 0.6); }
  color *= mix(vec3f(0.85, 1.05, 0.8), vec3f(1.2, 1.05, 0.95), r.z);
  // Dark at the ground, where other blades take the light. Far away, all is one color again.
  color *= mix(mix(0.42, 1.55, high), 1.0, smoothstep(4.0, 9.5, far));
  if (is_flower && (!is_near || corner > 2u)) {
    let hue = fract(kind * 173.0 + 0.4 * noise(p * 0.5));
    color = select(select(vec3f(0.75, 0.72, 0.65), vec3f(0.75, 0.5, 0.05), hue > 0.45), vec3f(0.3, 0.15, 0.5), hue > 0.8);
  }
  o.color = zoned(color, select(cell_at(cell), 0u, is_out));
  return o;
}
@fragment fn paint_blade(i: Blade) -> @location(0) vec4f {
  let p = on_map(vec3f(i.root, 0.0)); let far = length(g.eye.xyz - i.at); let cell = vec2i(floor(p));
  let code = select(cell_at(cell), 0u, is_beyond(cell));
  return layered(shown(hazed(edged(marked(shaded(i.color, normalize(i.normal), i.at, 0.7, 0.15, 1.0, 0), code, p, far), p, far), i.at)), i.root, 0.3);
}
