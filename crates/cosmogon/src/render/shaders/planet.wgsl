// Cosmogon planet globe shader.
//
// Lighting is computed per planet from its *own* star direction (passed as a uniform),
// not from engine lights, so every planet in every system is lit correctly regardless of
// distance. Adds: procedural detail finer than the baked texture when zoomed in, zonal
// flow on giants, self-emission (lava, hot spots, thermal glow), moon eclipse shadows and
// ring shadows. Output is linear HDR; Bevy's tonemapping and bloom run afterwards.

#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::view
#import cosmogon::common::{fbm4, vnoise, dir_from_uv, eclipse_light, perturb_normal}

struct PlanetUniform {
    // xyz: direction to the star (world space), w: illumination intensity
    sun: vec4<f32>,
    // rgb: star colour, w: star angular radius seen from the planet (radians)
    sun_color: vec4<f32>,
    // rgb: atmosphere scattering colour, a: strength
    atmo: vec4<f32>,
    // x: cloud longitude offset, y: cloud opacity, z: city-light intensity, w: ocean specular
    params: vec4<f32>,
    // rgb: emission colour (linear), w: emission strength
    emission: vec4<f32>,
    // x: style (0 solid, 1 giant, 2 cloud deck), y: detail strength, z: flow phase, w: seed
    look: vec4<f32>,
    // xyz: centre relative to the camera, w: radius (m)
    center: vec4<f32>,
    // x: inner radius / R, y: outer radius / R, z: opacity, w: 1 when ringed
    ring: vec4<f32>,
    // xyz: ring-plane normal (world)
    ring_normal: vec4<f32>,
    // Quaternion rotating world-frame offsets into the body's own (spinning) frame
    orient: vec4<f32>,
    // x: molten glow 0..1, y: melt temperature (K), z: giant storm activity 0..1
    heat: vec4<f32>,
    // Shadow-casting moons (and a moon's parent, which also lights it): xyz offset / R, w: radius / R (0 = unused)
    occluders: array<vec4<f32>, 4>,
};

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> planet: PlanetUniform;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var albedo_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var albedo_samp: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var cloud_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var cloud_samp: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var lights_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(6) var lights_samp: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(7) var emission_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(8) var emission_samp: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(9) var ring_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(10) var ring_samp: sampler;

// Light reaching a point after moons and rings have had their say.
fn shadowing(p: vec3<f32>, l: vec3<f32>) -> f32 {
    var lit = eclipse_light(p, l, planet.occluders, planet.sun_color.w);
    if (planet.ring.w > 0.5) {
        let n = planet.ring_normal.xyz;
        let dn = dot(l, n);
        if (abs(dn) > 1e-4) {
            let t = -dot(p, n) / dn;
            if (t > 0.0) {
                let r = length(p + l * t);
                if (r > planet.ring.x && r < planet.ring.y) {
                    let u = (r - planet.ring.x) / (planet.ring.y - planet.ring.x);
                    let a = textureSampleLevel(ring_tex, ring_samp, vec2<f32>(u, 0.5), 0.0).a;
                    lit *= 1.0 - a * 0.92;
                }
            }
        }
    }
    return lit;
}

// Rotate a world-frame vector into the body's spinning frame.
fn to_body(v: vec3<f32>) -> vec3<f32> {
    let q = planet.orient;
    return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}

// Inverse of dir_from_uv.
fn uv_from_dir(d: vec3<f32>) -> vec2<f32> {
    return vec2<f32>(fract(atan2(d.y, d.x) / 6.2831853), acos(clamp(d.z, -1.0, 1.0)) / 3.1415927);
}

fn rand1(x: f32) -> f32 {
    return fract(sin(x) * 43758.5453);
}

// Long-lived oval storms riding the bands (deterministic per world, visual only). The first
// is large and reddish, like a great red spot; the others are pale ovals.
// Zonal jet: how far the band at latitude `lat` has drifted per unit of flow phase.
fn jet_at(lat: f32, seed: f32) -> f32 {
    return 0.006 * cos(lat * 14.0 + seed) + 0.003 * cos(lat * 5.0);
}

// `u0` is the unsheared longitude: each storm drifts with the jet at its own latitude as a
// whole, instead of being smeared by the latitude-dependent band shear.
// `activity` is the world's band turbulence: Jupiter 1 gets a red spot, Saturn and Neptune
// only faint pale ovals, near-featureless Uranus none.
fn storms(base_in: vec3<f32>, u0: f32, v: f32, seed: f32, flow: f32, activity: f32) -> vec3<f32> {
    var base = base_in;
    if (activity < 0.2) {
        return base;
    }
    let red = activity > 0.7;
    let strength = clamp(activity * 1.3, 0.0, 1.0);
    let count = 1 + i32(rand1(seed * 3.7) * 3.0);
    for (var i = 0; i < count; i++) {
        let fi = f32(i);
        let su = rand1(seed * 1.31 + fi * 17.17);
        let sv = 0.5 + (rand1(seed * 2.17 + fi * 7.91) - 0.5) * 0.42;
        let size = select(mix(0.018, 0.032, rand1(seed + fi * 5.3)), mix(0.035, 0.055, rand1(seed * 0.7)), i == 0 && red);
        var du = u0 + jet_at(1.5707963 - sv * 3.1415927, seed) * flow - su;
        du = du - round(du);
        let stretch = 2.2 / max(sin(sv * 3.1415927), 0.2);
        let e = (du * du) / (size * size * stretch * stretch * 0.25) + ((v - sv) * (v - sv)) / (size * size);
        if (e < 1.6) {
            let ang = atan2(v - sv, du * 0.5 / stretch) + e * 3.5;
            let swirl = vnoise(vec3<f32>(cos(ang) * 2.5, sin(ang) * 2.5, e * 2.0 + seed));
            let core = 1.0 - smoothstep(0.55, 1.0, e);
            let collar = smoothstep(0.75, 1.0, e) * (1.0 - smoothstep(1.0, 1.5, e));
            let tint = select(vec3<f32>(1.0, 0.98, 0.95), base * vec3<f32>(1.2, 0.68, 0.5), i == 0 && red);
            base = mix(base, tint * (0.9 + 0.16 * swirl), core * select(0.6, 0.9, i == 0 && red) * strength);
            // Ovals are outlined by a darker, turbulent wake where they shear the band.
            base = mix(base, base * vec3<f32>(0.62, 0.55, 0.5), collar * (0.55 + 0.25 * swirl) * strength * strength);
        }
    }
    return base;
}

// Sunlight colour after the slant path through the air: blue is scattered out first, so
// light grazing in near the terminator arrives orange, then red. Normalised to 1 at noon.
fn airmass_tint(mu: f32) -> vec3<f32> {
    if (planet.atmo.a <= 0.0 || (planet.look.x > 0.5 && planet.look.x < 1.5)) {
        return vec3<f32>(1.0);
    }
    let b = planet.atmo.rgb / max(max(planet.atmo.r, planet.atmo.g), max(planet.atmo.b, 1e-3));
    let air = 1.0 / max(mu, 0.035) - 1.0;
    return exp(-b * planet.atmo.a * 0.22 * air);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    var n = normalize(in.world_normal);
    let l = normalize(planet.sun.xyz);
    let v = normalize(view.world_position - in.world_position.xyz);
    let style = planet.look.x;
    let seed = planet.look.w;
    let d = dir_from_uv(in.uv);
    // Detail is defined against the full-resolution texture (4096 texels around), not the
    // one currently loaded, so a world still baking looks soft rather than noisy.
    let tex_w = 4096.0;

    // How far we are past the texture's resolution: 0 when a texel covers a pixel or less.
    let texel_px = fwidth(in.uv.x) * tex_w;
    let zoom = clamp(1.0 - texel_px * 1.5, 0.0, 1.0) * planet.look.y;

    var uv = in.uv;
    if (style > 0.5 && style < 1.5) {
        // Giants: bands drift at different speeds (zonal jets), and fine turbulence
        // displaces the lookup so structure continues below the texture resolution.
        let lat = asin(clamp(d.z, -1.0, 1.0));
        let jet = jet_at(lat, seed);
        uv.x += jet * planet.look.z;
        let q = vec3<f32>(d.x * 900.0, d.y * 900.0, d.z * 2400.0) + seed;
        let warp = vec2<f32>(fbm4(q), fbm4(q + vec3<f32>(5.2, 1.3, 7.7))) * 0.35 / tex_w;
        uv += warp * zoom;
        // Band edges shear into festoons and eddies at a scale readable from any distance.
        let drift = planet.look.z * 0.0004;
        let fq = vec3<f32>(d.x * 4.0 + drift, d.y * 4.0 - drift, d.z * 22.0) + vec3<f32>(seed * 0.37);
        uv.y += fbm4(fq) * 0.010 + fbm4(fq * 3.1) * 0.003;
    }

    let surf = textureSample(albedo_tex, albedo_samp, uv);
    var base = surf.rgb;
    if (style > 0.5 && style < 1.5) {
        // Richer belts and zones than the baked map alone.
        let lum = dot(base, vec3<f32>(0.3, 0.59, 0.11));
        base = clamp((mix(vec3<f32>(lum), base, 1.45) - vec3<f32>(0.6)) * 1.2 + vec3<f32>(0.6), vec3<f32>(0.0), vec3<f32>(1.0));
        base = storms(base, in.uv.x, uv.y, seed, planet.look.z, planet.heat.z);
    }
    let cloud_uv = vec2<f32>(fract(uv.x + planet.params.x), uv.y);
    // Clouds burn off over a molten surface.
    var cloud = textureSample(cloud_tex, cloud_samp, cloud_uv).r * planet.params.y * (1.0 - clamp(planet.heat.x * 3.0, 0.0, 1.0));

    // Procedural detail beyond the texture: albedo variation, and bump-mapped relief on
    // solid worlds so craters and ridges keep catching the light up close.
    let k = tex_w / 6.2831853;
    let fine = fbm4(d * k * 3.0 + seed);
    let finer = vnoise(d * k * 24.0 + seed);
    if (style < 0.5) {
        base *= 1.0 + zoom * (0.10 * fine + 0.05 * finer);
        let h = (fine * 0.8 + finer * 0.1) * planet.center.w / tex_w * 0.3 * zoom;
        n = perturb_normal(n, in.world_position.xyz, h);
        cloud *= 1.0 + zoom * 0.5 * fine;
    } else if (style < 1.5) {
        base *= 1.0 + zoom * 0.06 * fine;
    } else {
        base *= 1.0 + zoom * (0.05 * fine + 0.02 * finer);
    }

    let p = (in.world_position.xyz - planet.center.xyz) / planet.center.w;
    let shadow = shadowing(p, l);
    let ng = normalize(in.world_normal);
    // Water stays smooth; relief bump applies to land only.
    let water = surf.a * planet.params.w;
    n = normalize(mix(n, ng, water));
    let ndl = dot(n, l);
    let mu_geo = dot(ng, l);
    let ndv = max(dot(n, v), 0.0);
    let tint = airmass_tint(max(mu_geo, 0.0));

    // Airless rock (Moon, Mercury) back-scatters: Lommel–Seeliger keeps the full disc flat
    // instead of fading to the limb like a Lambert ball.
    var diffuse = max(ndl, 0.0);
    if (style < 0.5 && planet.atmo.a < 0.05) {
        let ls = 2.0 * max(ndl, 0.0) / (max(ndl, 0.0) + ndv + 1e-4);
        diffuse = mix(diffuse, ls, 0.7);
    }

    // Cloud shadows: look up the cloud deck where the sun ray towards this point crosses it.
    let lb = to_body(l);
    let mu_b = dot(d, lb);
    let reach = 0.006 / max(mu_b, 0.12);
    let shadow_uv = uv_from_dir(normalize(d + (lb - d * mu_b) * reach));
    let shadow_cloud = textureSampleGrad(cloud_tex, cloud_samp, vec2<f32>(fract(shadow_uv.x + planet.params.x), shadow_uv.y), dpdx(cloud_uv), dpdy(cloud_uv)).r
        * planet.params.y * (1.0 - clamp(planet.heat.x * 3.0, 0.0, 1.0));
    let ground_light = tint * diffuse * shadow * (1.0 - 0.55 * clamp(shadow_cloud, 0.0, 1.0));
    // A soft terminator stands in for atmospheric twilight, coloured by the long air path.
    let twilight = smoothstep(-0.12, 0.08, ndl) * 0.06 * planet.atmo.a * shadow * mix(tint, vec3<f32>(1.0), 0.3);

    // A whisper of starlight/airglow keeps the night side from being pure black. Its albedo is
    // capped: otherwise bright ice in polar night (Mars's north cap in winter) glows as a
    // grey disc against dark rock, though nothing lights it.
    var color = base * (ground_light + twilight) + min(base, vec3<f32>(0.12)) * 0.02;

    // Planetshine: the parent's sunlit face lights a moon's night side (Saturnshine on
    // Enceladus, Jupitershine on Europa, earthshine on the Moon): lit fraction of its disc
    // seen from here × its solid angle × Lambert.
    // That is ~1e-4 of sunlight for earthshine: real, and seen by a dark-adapted eye, but
    // black on a display. Compress it like the eye does (x^0.25, order kept: Saturnshine >
    // Jupitershine > earthshine), capped at 5% so it never outshines the lit crescent.
    // ponytail: one albedo (0.5) and one cool-grey tint for every parent; pass the real ones if a dark or red parent matters.
    var shine = 0.0;
    for (var i = 0; i < 4; i++) {
        let o = planet.occluders[i];
        if (o.w > 0.0) {
            let to_o = o.xyz - p;
            let dist = length(to_o);
            let od = to_o / dist;
            let phase = 0.5 - 0.5 * dot(od, l);
            let irradiance = 0.5 * phase * (o.w / dist) * (o.w / dist);
            shine += min(0.25 * pow(irradiance, 0.25), 0.05) * max(dot(n, od), 0.0);
        }
    }
    // Seen in such dim light the surface colour fades to a cool grey (Purkinje shift).
    color += dot(base, vec3<f32>(0.2126, 0.7152, 0.0722)) * shine * vec3<f32>(0.78, 0.88, 1.0);

    // Oceans: a pinpoint sun glint, a broad glitter path, and the sky in the Fresnel rim.
    let h = normalize(l + v);
    let ndh = max(dot(n, h), 0.0);
    let fresnel = 0.02 + 0.98 * pow(1.0 - ndv, 5.0);
    let sun_spec = (pow(ndh, 2000.0) * 0.25 + pow(ndh, 160.0) * 0.03 * (0.6 + 0.8 * finer)) * (0.3 + fresnel);
    let day = smoothstep(-0.08, 0.25, mu_geo) * shadow;
    let sky = planet.atmo.rgb * planet.atmo.a * 0.06 * fresnel * day;
    color += (vec3<f32>(1.0, 0.95, 0.85) * tint * sun_spec * max(ndl, 0.0) * shadow + sky) * water * (1.0 - cloud);

    // Clouds: lit with a soft wrap (light diffuses through the deck), thin clouds a little
    // greyer than thick tops, reddened at sunset like the ground.
    let wrap = clamp((mu_geo + 0.22) / 1.22, 0.0, 1.0) * shadow;
    let cloud_col = vec3<f32>(0.95) * mix(0.78, 1.0, clamp(cloud, 0.0, 1.0)) * (tint * wrap + twilight);
    color = mix(color, cloud_col, clamp(cloud, 0.0, 1.0));

    // Haze-topped giants and cloud decks darken toward the limb.
    if (style > 0.5) {
        color *= mix(0.45, 1.0, pow(max(dot(ng, v), 0.0), 0.45));
    }

    color *= planet.sun_color.rgb * planet.sun.w;

    // Self-emission: lava and hot spots, and the thermal glow of hot giants' night sides.
    let night = 1.0 - smoothstep(-0.18, 0.05, dot(normalize(in.world_normal), l));
    let emit = textureSample(emission_tex, emission_samp, uv).r;
    color += planet.emission.rgb * planet.emission.w * emit * mix(0.25, 1.0, night) * (1.0 + 0.3 * zoom * fine);

    // A molten surface after a giant impact: incandescent cracks on a darkening crust.
    if (planet.heat.x > 0.001) {
        let crack = 1.0 - abs(fbm4(d * 18.0 + seed * 3.1));
        let veins = pow(clamp(crack, 0.0, 1.0), 6.0);
        let tk = planet.heat.y / 1000.0;
        let glow_col = vec3<f32>(1.0, clamp(0.12 * tk * tk, 0.08, 0.55), clamp(0.012 * tk * tk * tk, 0.0, 0.18));
        let g = planet.heat.x;
        color = color * (1.0 - 0.92 * g) + glow_col * g * (0.45 + 3.0 * veins) * 1.8;
    }

    // Artificial lights on the night side — the signature of an industrial civilization.
    // Up close the lights texture is coarser than a city: break each texel into street-scale
    // clusters so it reads as settlements rather than glowing squares.
    // Measured against the lights texture's own size: it is far coarser than the albedo.
    let lights_w = f32(textureDimensions(lights_tex).x);
    let lights_zoom = clamp(1.0 - fwidth(in.uv.x) * lights_w * 1.5, 0.0, 1.0);
    let lk = lights_w / 6.2831853;
    let streets = smoothstep(0.5, 0.85, vnoise(d * lk * 10.0 + seed * 1.7)) * 1.4
        + 0.9 * smoothstep(0.62, 0.95, vnoise(d * lk * 18.0 + seed));
    let lights = textureSample(lights_tex, lights_samp, in.uv).r * mix(1.0, streets, lights_zoom);
    color += vec3<f32>(1.0, 0.68, 0.32) * lights * night * (1.0 - 0.75 * cloud) * planet.params.z;

    return vec4<f32>(color, 1.0);
}
