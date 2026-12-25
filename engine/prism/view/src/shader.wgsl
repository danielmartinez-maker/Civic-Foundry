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
  map: vec4f,        // columns and rows; z: whether cells have edges
  spans: vec4f,      // half the width of each map of shadows
};
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var shadow_map: texture_depth_2d_array;
@group(0) @binding(2) var shadow_near: sampler_comparison;
@group(0) @binding(3) var covers: texture_2d<u32>;
@group(0) @binding(4) var wet: texture_2d<f32>;
@group(0) @binding(5) var soft: sampler;
@group(0) @binding(6) var<uniform> dyes: array<vec4f, 256>;
@group(0) @binding(7) var layer: texture_2d<f32>;
@group(1) @binding(0) var<uniform> sun_view: mat4x4f;

// Covers of cells.
const FOREST = 1u; const ROCK = 2u; const WATER = 3u;
const LOCAL = 4u; const COLLECTOR = 5u; const ARTERIAL = 6u; const LOT = 7u;

fn hash(p: vec2f) -> f32 { var q = fract(vec3f(p.xyx) * 0.1031); q += dot(q, q.yzx + 33.33); return fract((q.x + q.y) * q.z); }
fn noise(p: vec2f) -> f32 {
  let i = floor(p); let f = fract(p); let u = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash(i), hash(i + vec2f(1, 0)), u.x), mix(hash(i + vec2f(0, 1)), hash(i + vec2f(1, 1)), u.x), u.y);
}
fn fbm(p: vec2f) -> f32 { return noise(p) * 0.5 + noise(p * 2.03 + 7.1) * 0.27 + noise(p * 4.1 + 3.7) * 0.15 + noise(p * 8.3 + 1.3) * 0.08; }

fn lit(at: vec3f, n: vec3f) -> f32 {
  for (var c = 0; c < 3; c++) {
    let texel = 2.0 * g.spans[c] / 2048.0;
    let p = g.shadows[c] * vec4f(at + n * texel * 3.0, 1.0);
    let uv = p.xy * vec2f(0.5, -0.5) + 0.5;
    if (all(uv > vec2f(0.004)) && all(uv < vec2f(0.996)) && p.z > 0.0 && p.z < 1.0) {
      var sum = 0.0;
      for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
        sum += textureSampleCompareLevel(shadow_map, shadow_near, uv + vec2f(f32(x), f32(y)) / 2048.0, c, p.z);
      } }
      return sum / 9.0;
    }
  }
  return 1.0;
}
fn sky_at(d: vec3f) -> vec3f {
  let up = clamp(d.z, 0.0, 1.0);
  var c = mix(g.horizon.rgb, g.sky.rgb * 1.15, pow(up, 0.45));
  let s = max(dot(d, g.sun.xyz), 0.0);
  c += g.sun_color.rgb * (pow(s, 900.0) * 6.0 + pow(s, 12.0) * 0.09);
  return c;
}
fn hazed(c: vec3f, at: vec3f) -> vec3f {
  let d = at - g.eye.xyz; let far = length(d);
  let h = 1.0 - exp(-far * g.horizon.w * exp(-max(at.z, 0.0) * 0.024));
  return mix(c, sky_at(normalize(vec3f(d.xy, max(d.z, far * 0.04)))), clamp(h, 0.0, 0.93));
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
  let v = normalize(g.eye.xyz - at); let l = g.sun.xyz; let h = normalize(v + l);
  let nl = max(dot(n, l), 0.0);
  var s = 0.0; if (nl > 0.0) { s = lit(at, n); }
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
    case 9u: { c *= 0.7 + 0.6 * fbm(i.at.xy * 9.0); }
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
fn wet_at(p: vec2f) -> f32 { return textureSampleLevel(wet, soft, (p * 4.0 + 0.5) / (g.map.xy * 4.0 + 1.0), 0.0).r; }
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
  var mark = 0.0;
  if (!is_crossing) {
    let dash = step(0.45, fract(run * 3.0));
    if (cover == ARTERIAL) {
      mark = 1.0 - smoothstep(0.008, 0.008 + aa, abs(abs(across) - 0.215));
      mark *= dash;
      c = mix(vec3f(0.08, 0.13, 0.04) * (0.7 + 0.6 * small), c, smoothstep(0.045, 0.05 + aa, abs(across)));
    } else { mark = (1.0 - smoothstep(0.006, 0.006 + aa, abs(across))) * dash; }
  }
  c = mix(c, vec3f(0.75, 0.7, 0.55), mark * 0.8);
  let joint = max(step(0.95, fract(p.x * 8.0)), step(0.95, fract(p.y * 8.0))) * (1.0 - smoothstep(3.0, 10.0, far));
  let pavement = vec3f(0.36, 0.35, 0.33) * (0.85 + 0.3 * small) * (1.0 - 0.25 * joint);
  c = mix(c, pavement, smoothstep(half, half + aa, edge));
  c *= 1.0 - 0.45 * smoothstep(0.022, 0.0, abs(edge - half));
  return shade(c, n, i.at, 0.75, 0.3, 1.0) + c * lamps(p) * 3.0;
}
@fragment fn paint_ground(i: Land) -> @location(0) vec4f {
  var n = normalize(i.normal); let p = on_map(i.at); let far = length(g.eye.xyz - i.at);
  let steep = 1.0 - n.z; let cell = vec2i(floor(p)); let is_out = is_beyond(cell);
  var code = cell_at(cell); if (is_out) { code = select(0u, code & 7u, is_road(cell)); }
  let cover = code & 7u;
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
  var water = wet_at(p); if (is_out) { water = max(i.wild, 0.0); }
  let meadow = mix(vec3f(0.085, 0.135, 0.035), vec3f(0.19, 0.2, 0.065), smoothstep(0.3, 0.7, big * 0.6 + mid * 0.4));
  let scrub = mix(vec3f(0.17, 0.15, 0.075), vec3f(0.1, 0.115, 0.045), mid);
  let bands = mix(mid, 0.5 + 0.5 * sin(i.at.z * 9.0 + mid * 5.0 + small), 1.0 - smoothstep(12.0, 35.0, far));
  let stone = mix(vec3f(0.13, 0.115, 0.1), vec3f(0.27, 0.25, 0.225), 0.55 * small + 0.45 * bands) * (0.7 + 0.6 * fine);
  let gravel = mix(vec3f(0.3, 0.27, 0.22), vec3f(0.42, 0.39, 0.33), fine) * (0.8 + 0.4 * small);
  var c = mix(meadow, scrub, smoothstep(0.12, 0.3, steep + (mid - 0.5) * 0.12));
  c = mix(c, scrub * 0.95 + 0.03, smoothstep(13.0, 30.0, i.at.z + (big - 0.5) * 15.0));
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
  c *= 0.72 + 0.56 * fine;
  c = mix(c, stone, smoothstep(0.17, 0.27, steep + (small - 0.5) * 0.12 + (mid - 0.5) * 0.08));
  let snow = smoothstep(33.0, 38.0, i.at.z + (mid - 0.5) * 8.0 - steep * 12.0);
  c = mix(c, vec3f(0.78, 0.82, 0.88), snow * smoothstep(0.42, 0.25, steep + (small - 0.5) * 0.2));
  let shore = smoothstep(0.12, 0.4, water + (mid - 0.5) * 0.2);
  c = mix(c, gravel, shore * (1.0 - snow));
  if (cover == LOT) { c = mix(vec3f(0.1, 0.16, 0.045), vec3f(0.15, 0.19, 0.06), small) * (0.7 + 0.6 * fine); }
  c = zoned(c, code);
  return layered(shown(hazed(edged(marked(shade(c, n, i.at, 0.85, 0.12, 1.0), code, p, far), p, far), i.at)), i.at.xy, 0.3);
}
@fragment fn paint_water(i: Land) -> @location(0) vec4f {
  let p = on_map(i.at); let t = g.eye.w;
  let is_out = is_beyond(vec2i(floor(p))); var water = wet_at(p); if (is_out) { water = max(i.wild, 0.0); }
  let far = length(g.eye.xyz - i.at); let calm = 0.11 * (1.0 - smoothstep(20.0, 100.0, far));
  let a = p * 3.0 + vec2f(t * 0.5, t * 0.22); let b = p * 5.3 - vec2f(t * 0.32, -t * 0.4);
  let right = vec2f(0.2, 0.0); let down = vec2f(0.0, 0.2);
  let tilt = vec2f((noise(a) - noise(a + right)) * 5.0 + (noise(b) - noise(b + right)) * 3.0,
                   (noise(a + down) - noise(a)) * 5.0 + (noise(b + down) - noise(b)) * 3.0);
  let n = normalize(vec3f(tilt * calm, 1.0));
  let v = normalize(i.at - g.eye.xyz); let r = reflect(v, n);
  let f = 0.03 + 0.97 * pow(1.0 - max(dot(-v, n), 0.0), 5.0);
  let deep = smoothstep(0.45, 0.95, water); let s = lit(i.at, vec3f(0.0, 0.0, 1.0));
  let body = mix(vec3f(0.12, 0.19, 0.15), vec3f(0.012, 0.055, 0.07), deep) * (g.sky.rgb + g.sun_color.rgb * 0.35 * s);
  var c = mix(body, sky_at(vec3f(r.xy, abs(r.z) + 0.02)), f);
  c += g.sun_color.rgb * pow(max(dot(r, g.sun.xyz), 0.0), 220.0) * 3.0 * s;
  let foam = smoothstep(0.62, 0.8, noise(p * 7.0 + vec2f(t * 0.6, 0.0))) * (1.0 - smoothstep(0.42, 0.58, water));
  c = mix(c, vec3f(0.7) * (g.sky.rgb + g.sun_color.rgb * s * 0.7), foam * 0.6);
  if (!is_out) { c = marked(c, cell_at(vec2i(floor(p))), p, far); }
  c = edged(c, p, far);
  let cover = smoothstep(0.33, 0.55, water) * mix(0.72, 0.97, max(deep, f));
  return layered(vec4f(shown(hazed(c, i.at)).rgb, cover), i.at.xy, 0.3);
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
  var c = sky_at(d);
  if (d.z > 0.02) {
    let p = d.xy / (d.z + 0.12) * 1.6 + g.eye.w * 0.004; let k = fbm(p) ;
    let cover = smoothstep(0.5, 0.78, k) * smoothstep(0.02, 0.2, d.z);
    c = mix(c, (g.sun_color.rgb * 0.38 + g.sky.rgb * 0.9) * (1.15 - 0.5 * fbm(p * 1.9 + 4.0)), cover * 0.85);
    let star = hash(floor(d.xy / (d.z + 1.0) * 420.0)); c += vec3f(0.9) * step(0.9985, star) * g.sun.w * (1.0 - cover);
  }
  return shown(c);
}
