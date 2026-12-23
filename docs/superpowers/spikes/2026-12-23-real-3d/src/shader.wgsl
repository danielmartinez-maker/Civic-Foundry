struct Globals {
  view_proj: mat4x4f,
  shadow: array<mat4x4f, 3>,
  eye: vec4f,        // w: time
  sun: vec4f,        // w: how much night there is
  sun_color: vec4f,
  sky: vec4f,        // light from above; w: size of the screen, down
  horizon: vec4f,    // w: haze
  forward: vec4f, right: vec4f, up: vec4f, // of the camera; w of the first two: how wide it sees
  map: vec4f,        // width, height, level of the river
};
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var shadow_map: texture_depth_2d_array;
@group(0) @binding(2) var shadow_near: sampler_comparison;
@group(0) @binding(3) var kinds: texture_2d<u32>;
@group(0) @binding(4) var wet: texture_2d<f32>;
@group(0) @binding(5) var soft: sampler;
struct Cascade { matrix: mat4x4f };
@group(1) @binding(0) var<uniform> cascade: Cascade;

fn hash(p: vec2f) -> f32 { var q = fract(vec3f(p.xyx) * 0.1031); q += dot(q, q.yzx + 33.33); return fract((q.x + q.y) * q.z); }
fn noise(p: vec2f) -> f32 {
  let i = floor(p); let f = fract(p); let u = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash(i), hash(i + vec2f(1, 0)), u.x), mix(hash(i + vec2f(0, 1)), hash(i + vec2f(1, 1)), u.x), u.y);
}
fn fbm(p: vec2f) -> f32 { return noise(p) * 0.5 + noise(p * 2.03 + 7.1) * 0.27 + noise(p * 4.1 + 3.7) * 0.15 + noise(p * 8.3 + 1.3) * 0.08; }

fn lit(at: vec3f, n: vec3f) -> f32 {
  for (var c = 0; c < 3; c++) {
    let p = g.shadow[c] * vec4f(at + n * (0.012 * f32(1 + c * 4)), 1.0);
    let uv = p.xy * vec2f(0.5, -0.5) + 0.5;
    if (all(uv > vec2f(0.004)) && all(uv < vec2f(0.996)) && p.z > 0.0 && p.z < 1.0) {
      var sum = 0.0;
      let texel = 1.0 / 2048.0;
      for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
        sum += textureSampleCompareLevel(shadow_map, shadow_near, uv + vec2f(f32(x), f32(y)) * texel, c, p.z);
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
  let h = 1.0 - exp(-far * g.horizon.w * exp(-max(at.z, 0.0) * 0.012));
  return mix(c, sky_at(normalize(vec3f(d.xy, max(d.z, far * 0.04)))), clamp(h, 0.0, 0.93));
}
fn shown(c: vec3f) -> vec4f {
  let x = c * 0.6;
  let m = clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3f(0.0), vec3f(1.0));
  return vec4f(pow(m, vec3f(1.0 / 2.2)), 1.0);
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

struct Seen { @builtin(position) clip: vec4f, @location(0) at: vec3f, @location(1) normal: vec3f, @location(2) color: vec3f, @location(3) @interpolate(flat) finish: u32, @location(4) local: vec3f, @location(5) @interpolate(flat) seed: f32 };
struct Piece { @location(0) at: vec4f, @location(1) normal: vec4f, @location(2) color: vec4f, @location(3) place: vec4f, @location(4) look: vec4f };
fn placed(v: Piece) -> vec3f {
  let p = v.at.xyz * 4.0 * v.look.x; let c = cos(v.place.w); let s = sin(v.place.w);
  var at = vec3f(p.x * c - p.y * s, p.x * s + p.y * c, p.z) + v.place.xyz;
  return at;
}
fn dyed(k: u32, seed: f32) -> vec3f {
  let r = fract(seed * 13.7 + f32(k) * 0.31);
  var walls = array<vec3f, 8>(vec3f(.72,.66,.55), vec3f(.55,.24,.16), vec3f(.62,.63,.62), vec3f(.75,.58,.36), vec3f(.36,.42,.46), vec3f(.8,.77,.7), vec3f(.46,.33,.24), vec3f(.55,.6,.5));
  var roofs = array<vec3f, 4>(vec3f(.17,.16,.16), vec3f(.33,.13,.08), vec3f(.22,.2,.18), vec3f(.12,.17,.2));
  if (k == 1u) { return walls[u32(r * 7.99)]; }
  if (k == 2u) { return roofs[u32(r * 3.99)]; }
  return mix(vec3f(.12,.2,.3), vec3f(.5,.16,.1), step(0.5, r));
}
@vertex fn piece(v: Piece) -> Seen {
  var o: Seen; o.at = placed(v); o.clip = g.view_proj * vec4f(o.at, 1.0);
  let c = cos(v.place.w); let s = sin(v.place.w); let n = v.normal.xyz;
  o.normal = vec3f(n.x * c - n.y * s, n.x * s + n.y * c, n.z);
  let bits = u32(round(v.at.w * 32767.0)); o.finish = bits & 255u; let dye = bits >> 8u;
  o.color = v.color.rgb * v.color.rgb; if (dye > 0u) { o.color *= dyed(dye, v.look.y); }
  if (o.finish == 8u) { o.color *= mix(vec3f(0.62, 0.85, 0.7), vec3f(1.25, 1.12, 0.8), fract(v.look.y * 7.3)); }
  o.local = v.at.xyz * 4.0; o.seed = v.look.y; return o;
}
@vertex fn piece_shadow(v: Piece) -> @builtin(position) vec4f { return cascade.matrix * vec4f(placed(v), 1.0); }
@fragment fn piece_paint(i: Seen, @builtin(front_facing) front: bool) -> @location(0) vec4f {
  let n = normalize(i.normal); var c = i.color; var rough = 0.8; var shine = 0.25;
  let near = 1.0 - smoothstep(12.0, 40.0, length(g.eye.xyz - i.at));
  let along = select(i.local.x, i.local.y, abs(n.x * cos(0.0)) > abs(n.y));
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
    let room = hash(floor(i.local.xy * 7.0 + 40.0) + floor(i.local.z * 7.5) * 17.0 + i.seed * 91.0);
    out += vec3f(1.5, 0.92, 0.42) * g.sun.w * step(0.52, room) * (0.45 + 0.6 * fract(room * 9.0));
    return shown(hazed(out, i.at));
  }
  var out = shade(c, n, i.at, rough, shine, mix(0.5, 1.0, clamp(i.local.z * 5.0, 0.0, 1.0)));
  if (i.finish == 7u) { out += c * (0.3 + 2.5 * g.sun.w); }
  if (i.finish == 8u) { out += c * g.sun_color.rgb * max(dot(-n, g.sun.xyz), 0.0) * 0.25; }
  return shown(hazed(out, i.at));
}

struct Land { @builtin(position) clip: vec4f, @location(0) at: vec3f, @location(1) normal: vec3f };
@vertex fn land(@location(0) at: vec3f, @location(1) normal: vec4f) -> Land {
  var o: Land; o.at = at; o.normal = normal.xyz; o.clip = g.view_proj * vec4f(at, 1.0); return o;
}
@vertex fn land_shadow(@location(0) at: vec3f, @location(1) normal: vec4f) -> @builtin(position) vec4f { return cascade.matrix * vec4f(at, 1.0); }
fn kind_at(p: vec2i) -> u32 { return textureLoad(kinds, clamp(p, vec2i(0), vec2i(g.map.xy) - 1), 0).r; }
fn lamp(at: vec3f) -> vec3f {
  // A lamp stands at every other corner of a street cell.
  let p = floor(at.xy / 2.0) * 2.0 + 1.0; let d = length(at.xy - p);
  return vec3f(1.5, 0.95, 0.5) * g.sun.w * 0.9 / (1.0 + d * d * 7.0);
}
@fragment fn land_paint(i: Land) -> @location(0) vec4f {
  var n = normalize(i.normal); let p = i.at.xy; let far = length(g.eye.xyz - i.at);
  let steep = 1.0 - n.z; let cell = vec2i(floor(p)); let kind = kind_at(cell);
  let big = fbm(p * 0.07); let mid = fbm(p * 0.6 + 11.0); let small = fbm(p * 5.0); 
  let fine = mix(0.5, fbm(p * 31.0), 1.0 - smoothstep(8.0, 45.0, far));
  if (kind == 2u) {
    let f = fract(p) - 0.5; var side = vec2f(0.0); var line = 1.0;
    let e = kind_at(cell + vec2i(1, 0)) == 2u; let w = kind_at(cell - vec2i(1, 0)) == 2u; let u = kind_at(cell + vec2i(0, 1)) == 2u; let d = kind_at(cell - vec2i(0, 1)) == 2u;
    let across = select(f.x, f.y, e || w); let run = select(p.y, p.x, e || w);
    let cross = (e || w) && (u || d);
    var edge = abs(across);
    if (cross) { edge = 0.0; let q = abs(f); if (q.x > 0.32 && q.y > 0.32) { edge = 0.5; }
      if (!e && f.x > 0.0) { edge = max(edge, f.x); } if (!w && f.x < 0.0) { edge = max(edge, -f.x); } if (!u && f.y > 0.0) { edge = max(edge, f.y); } if (!d && f.y < 0.0) { edge = max(edge, -f.y); } }
    var c = vec3f(0.055, 0.056, 0.06) * (0.75 + 0.5 * small) + 0.02 * (fine - 0.5);
    let aa = far / 900.0 + 0.004;
    let mark = (1.0 - smoothstep(0.008, 0.008 + aa, abs(across))) * step(0.45, fract(run * 3.0)) * select(1.0, 0.0, cross);
    c = mix(c, vec3f(0.75, 0.7, 0.55), mark * 0.8);
    let walk = smoothstep(0.32, 0.32 + aa, edge);
    let joint = max(step(0.95, fract(p.x * 8.0)), step(0.95, fract(p.y * 8.0))) * (1.0 - smoothstep(5.0, 18.0, far));
    c = mix(c, vec3f(0.36, 0.35, 0.33) * (0.85 + 0.3 * small) * (1.0 - 0.25 * joint), walk);
    c *= 1.0 - 0.45 * smoothstep(0.022, 0.0, abs(edge - 0.32));
    return shown(hazed(shade(c, n, i.at, 0.75, 0.3, 1.0) + c * lamp(i.at) * 3.0, i.at));
  }
  // Fine relief that the triangles are too large for.
  let bump = mix(0.5, 1.6, smoothstep(0.1, 0.4, steep)) * (1.0 - smoothstep(60.0, 260.0, far));
  let e2 = 0.06; let base = fbm(p * 1.7) + 0.35 * small;
  let dx = fbm((p + vec2f(e2, 0)) * 1.7) + 0.35 * fbm((p + vec2f(e2, 0)) * 5.0) - base; let dy = fbm((p + vec2f(0, e2)) * 1.7) + 0.35 * fbm((p + vec2f(0, e2)) * 5.0) - base;
  n = normalize(n + vec3f(-dx, -dy, 0.0) / e2 * 0.16 * bump);
  let water = textureSampleLevel(wet, soft, p / g.map.xy, 0.0).r;
  let meadow = mix(vec3f(0.085, 0.135, 0.035), vec3f(0.19, 0.2, 0.065), smoothstep(0.3, 0.7, big * 0.6 + mid * 0.4));
  let scrub = mix(vec3f(0.17, 0.15, 0.075), vec3f(0.1, 0.115, 0.045), mid);
  let bands = mix(mid, 0.5 + 0.5 * sin(i.at.z * 5.0 + mid * 5.0 + small), 1.0 - smoothstep(25.0, 70.0, far));
  let rock = mix(vec3f(0.13, 0.115, 0.1), vec3f(0.27, 0.25, 0.225), 0.55 * small + 0.45 * bands) * (0.7 + 0.6 * fine);
  let gravel = mix(vec3f(0.3, 0.27, 0.22), vec3f(0.42, 0.39, 0.33), fine) * (0.8 + 0.4 * small);
  var c = mix(meadow, scrub, smoothstep(0.12, 0.3, steep + (mid - 0.5) * 0.12) );
  c = mix(c, scrub * 0.95 + 0.03, smoothstep(26.0, 60.0, i.at.z + (big - 0.5) * 30.0));
  c *= 0.72 + 0.56 * fine;
  c = mix(c, rock, smoothstep(0.17, 0.27, steep + (small - 0.5) * 0.12 + (mid - 0.5) * 0.08));
  let snow = smoothstep(72.0, 80.0, i.at.z + (mid - 0.5) * 16.0 - steep * 25.0);
  c = mix(c, vec3f(0.78, 0.82, 0.88), snow * smoothstep(0.42, 0.25, steep + (small - 0.5) * 0.2));
  let shore = smoothstep(0.16, 0.42, water + (mid - 0.5) * 0.2);
  c = mix(c, gravel, shore * (1.0 - snow));
  if (kind == 1u) { c = mix(vec3f(0.1, 0.16, 0.045), vec3f(0.15, 0.19, 0.06), small) * (0.7 + 0.6 * fine); }
  return shown(hazed(shade(c, n, i.at, 0.85, 0.12, 1.0), i.at));
}
@vertex fn river(@location(0) at: vec3f, @location(1) normal: vec4f) -> Land {
  var o: Land; o.at = at; o.normal = normal.xyz; o.clip = g.view_proj * vec4f(at, 1.0); return o;
}
@fragment fn river_paint(i: Land) -> @location(0) vec4f {
  let p = i.at.xy; let t = g.eye.w; let water = textureSampleLevel(wet, soft, p / g.map.xy, 0.0).r;
  let far = length(g.eye.xyz - i.at); let calm = 0.11 * (1.0 - smoothstep(40.0, 200.0, far));
  let a = p * 3.0 + vec2f(t * 0.5, t * 0.22); let b = p * 5.3 - vec2f(t * 0.32, -t * 0.4);
  let n = normalize(vec3f((noise(a) - noise(a + vec2f(0.2, 0))) * 5.0 * calm + (noise(b) - noise(b + vec2f(0.2, 0))) * 3.0 * calm, (noise(a) - noise(a + vec2f(0, 0.2))) * 5.0 * calm + (noise(b) - noise(b + vec2f(0, 0.2))) * 3.0 * calm, 1.0));
  let v = normalize(i.at - g.eye.xyz); let r = reflect(v, n);
  let f = 0.03 + 0.97 * pow(1.0 - max(dot(-v, n), 0.0), 5.0);
  let deep = smoothstep(0.45, 0.95, water);
  let s = lit(i.at, vec3f(0, 0, 1));
  let body = mix(vec3f(0.12, 0.19, 0.15), vec3f(0.012, 0.055, 0.07), deep) * (g.sky.rgb + g.sun_color.rgb * 0.35 * s);
  var c = mix(body, sky_at(vec3f(r.xy, abs(r.z) + 0.02)), f);
  c += g.sun_color.rgb * pow(max(dot(r, g.sun.xyz), 0.0), 220.0) * 3.0 * s;
  let foam = smoothstep(0.62, 0.8, noise(p * 7.0 + vec2f(t * 0.6, 0.0))) * (1.0 - smoothstep(0.42, 0.58, water));
  c = mix(c, vec3f(0.7) * (g.sky.rgb + g.sun_color.rgb * s * 0.7), foam * 0.6);
  let o = shown(hazed(c, i.at)); let cover = smoothstep(0.33, 0.55, water) * mix(0.72, 0.97, max(deep, f));
  return vec4f(o.rgb, cover);
}
struct Sky { @builtin(position) clip: vec4f, @location(0) uv: vec2f };
@vertex fn sky(@builtin(vertex_index) k: u32) -> Sky {
  var o: Sky; let p = vec2f(f32((k << 1u) & 2u), f32(k & 2u)) * 2.0 - 1.0; o.uv = p; o.clip = vec4f(p, 0.0, 1.0); return o;
}
@fragment fn sky_paint(i: Sky) -> @location(0) vec4f {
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
