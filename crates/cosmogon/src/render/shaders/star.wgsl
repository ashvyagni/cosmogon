// Stellar photosphere: limb darkening, animated granulation and (for cool, active
// stars) starspots, in HDR so bloom turns the disc into a glare at a distance.

#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::view
#import cosmogon::common::{fbm4, vnoise}

struct StarUniform {
    // rgb: surface colour × intensity (linear HDR)
    color: vec4<f32>,
    // x: time (s), y: spot coverage 0..1, z: limb-darkening coefficient, w: seed
    params: vec4<f32>,
    // xyz: centre relative to the camera
    center: vec4<f32>,
};

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> star: StarUniform;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let n = normalize(in.world_normal);
    let v = normalize(view.world_position - in.world_position.xyz);
    let mu = clamp(dot(n, v), 0.0, 1.0);
    let u = star.params.z;
    let limb = 1.0 - u * (1.0 - mu) - 0.15 * (1.0 - mu) * (1.0 - mu);
    // Granulation: convection cells that slowly boil.
    let t = star.params.x * 0.002;
    let cells_n = select(60.0, star.center.w, star.center.w > 0.0);
    let d = n * cells_n + vec3<f32>(star.params.w);
    let cells = vnoise(d + vec3<f32>(t, -t, t)) * 0.6 + vnoise(d * 2.3 - vec3<f32>(t)) * 0.4;
    // Starspots: dark umbrae in active latitude bands.
    let lat = abs(n.y);
    let band = smoothstep(0.05, 0.25, lat) * (1.0 - smoothstep(0.45, 0.6, lat));
    let spots_n = fbm4(n * 7.0 + vec3<f32>(star.params.w * 3.0));
    let spot = smoothstep(0.45 - star.params.y * 0.4, 0.6 - star.params.y * 0.4, spots_n) * band * step(0.001, star.params.y);
    // Hue tells temperature here: blue is weak on cool stars, red weak on hot ones.
    let peak = max(max(star.color.r, star.color.g), max(star.color.b, 1e-4));
    let hue = star.color.rgb / peak;
    let cool = smoothstep(0.7, 0.15, hue.b);
    let hot = smoothstep(0.95, 0.6, hue.r);
    // Faculae: bright patches near the limb. Magnetic, convective-envelope features, so not on
    // hot stars, where they washed out the limb darkening.
    let faculae = smoothstep(0.2, 0.5, fbm4(n * 12.0)) * (1.0 - mu) * 0.3 * (1.0 - hot);
    // Fewer, larger cells (giants) have much higher contrast.
    let contrast = 0.07 + 0.35 * clamp(1.0 - cells_n / 60.0, 0.0, 1.0);
    let k = max(limb, 0.05) * (1.0 + contrast * cells + faculae) * (1.0 - 0.75 * spot);
    // Far away the disc is a few pixels and its HDR feeds the bloom glare. Resolved up close,
    // that same HDR clips to a flat white disc, so compress the peak to a level the tonemapper
    // keeps: limb darkening, granulation and spots then show.
    // fwidth(n) spikes at the silhouette (the normal turns fast there), which read as
    // "unresolved" and left a clipped white ring round the disc; × mu undoes that.
    // Fully resolved by ~60 px radius: a disc that size is plainly a sphere, and any later and
    // a hot star (point level ~400) stayed clipped white across mid distances.
    let resolved = smoothstep(0.08, 0.016, length(fwidth(n)) * max(mu, 0.02));
    // AgX bleaches bright colour, so a resolved M dwarf came out beige: pre-saturate cool
    // discs and keep them dimmer (they are, per area). Hot discs get a little headroom, but not
    // much: higher up AgX's shoulder they bleach to grey and the limb darkening flattens out.
    // Brightness blends geometrically: a hot star's point level (~200) mixed linearly with the
    // disc level (~1) stays clipped white until fully resolved.
    let cap = min(peak, 0.8 * (1.0 - 0.35 * cool) * (1.0 + 0.25 * hot));
    let col = mix(hue, pow(hue, vec3<f32>(1.0 + 0.6 * cool)), resolved) * peak * pow(cap / peak, resolved);
    // Up close the cooler, higher layers seen at the limb read redder (less so on hot stars),
    // and granulation shows. The warm centre tint is for Sun-like and cooler stars; on a hot
    // star it greyed the blue.
    let limb_col = mix(vec3<f32>(1.0, 0.5, 0.22), vec3<f32>(1.0, 0.82, 0.7), hot);
    let centre_col = mix(vec3<f32>(1.0, 0.93, 0.82), vec3<f32>(1.0), hot);
    let warm = mix(vec3<f32>(1.0), mix(limb_col, centre_col, sqrt(mu)), resolved);
    let grain = 1.0 + resolved * 0.12 * cells;
    return vec4<f32>(col * k * warm * grain, 1.0);
}
