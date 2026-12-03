use glow::HasContext;

pub fn compile_program(
    gl: &glow::Context,
    name: &str,
    vert_src: &str,
    frag_src: &str,
) -> Result<glow::Program, String> {
    unsafe {
        let vs = compile_shader(gl, name, glow::VERTEX_SHADER, vert_src)?;
        let fs = match compile_shader(gl, name, glow::FRAGMENT_SHADER, frag_src) {
            Ok(s) => s,
            Err(e) => {
                gl.delete_shader(vs);
                return Err(e);
            }
        };
        let prog = gl
            .create_program()
            .map_err(|e| format!("{name} create_program: {e}"))?;
        gl.attach_shader(prog, vs);
        gl.attach_shader(prog, fs);
        gl.link_program(prog);

        gl.detach_shader(prog, vs);
        gl.detach_shader(prog, fs);
        gl.delete_shader(vs);
        gl.delete_shader(fs);

        if !gl.get_program_link_status(prog) {
            let log = gl.get_program_info_log(prog);
            gl.delete_program(prog);
            return Err(format!("Shader link error ({name}):\n{log}"));
        }
        Ok(prog)
    }
}

unsafe fn compile_shader(
    gl: &glow::Context,
    name: &str,
    stage: u32,
    src: &str,
) -> Result<glow::Shader, String> {
    let shader = gl
        .create_shader(stage)
        .map_err(|e| format!("{name} create_shader: {e}"))?;
    gl.shader_source(shader, src);
    gl.compile_shader(shader);
    if !gl.get_shader_compile_status(shader) {
        let log = gl.get_shader_info_log(shader);
        gl.delete_shader(shader);
        let stage_name = if stage == glow::VERTEX_SHADER {
            "VERT"
        } else {
            "FRAG"
        };
        return Err(format!("Shader compile error ({name} {stage_name}):\n{log}"));
    }
    Ok(shader)
}

pub const SHADOW_VERT: &str = r#"
#version 330 core
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_normal;
layout(location = 2) in vec4 a_color;
layout(location = 3) in vec4 a_extra;

uniform mat4 u_light_vp;
uniform mat4 u_model;
uniform float u_time;
uniform float u_wind_strength;

void main() {
    vec4 wp = u_model * vec4(a_pos, 1.0);
    float wind_w = a_extra.z;
    if (wind_w > 0.001) {
        float gust = sin(u_time * 2.4 + wp.x * 0.65 + wp.z * 0.45)
                   + 0.45 * cos(u_time * 4.3 + wp.x * 1.4 - wp.z * 1.1);
        wp.x += gust * wind_w * u_wind_strength * 0.16;
        wp.z += cos(u_time * 2.1 + wp.z * 0.7) * wind_w * u_wind_strength * 0.11;
    }
    gl_Position = u_light_vp * wp;
}
"#;

pub const SHADOW_FRAG: &str = r#"
#version 330 core
void main() {
    // Depth written automatically
}
"#;

pub const CEL_VERT: &str = r#"
#version 330 core
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_normal;
layout(location = 2) in vec4 a_color;
layout(location = 3) in vec4 a_extra;

uniform mat4 u_vp;
uniform mat4 u_model;
uniform mat3 u_normal_mat;
uniform mat4 u_light_vp;
uniform float u_time;
uniform float u_wind_strength;

out vec3 v_world_pos;
out vec3 v_world_normal;
out vec4 v_color;
out vec4 v_extra;
out vec4 v_light_pos;
out vec3 v_local_pos;

void main() {
    vec4 wp = u_model * vec4(a_pos, 1.0);
    float wind_w = a_extra.z;
    if (wind_w > 0.001) {
        float gust = sin(u_time * 2.4 + wp.x * 0.65 + wp.z * 0.45)
                   + 0.45 * cos(u_time * 4.3 + wp.x * 1.4 - wp.z * 1.1);
        wp.x += gust * wind_w * u_wind_strength * 0.18;
        wp.z += cos(u_time * 2.1 + wp.z * 0.7) * wind_w * u_wind_strength * 0.12;
        wp.y -= abs(gust) * wind_w * u_wind_strength * 0.03;
    }
    v_world_pos = wp.xyz;
    v_local_pos = a_pos;
    v_world_normal = normalize(u_normal_mat * a_normal);
    v_color = a_color;
    v_extra = a_extra;
    v_light_pos = u_light_vp * wp;
    gl_Position = u_vp * wp;
}
"#;

pub const CEL_FRAG: &str = r#"
#version 330 core
in vec3 v_world_pos;
in vec3 v_world_normal;
in vec4 v_color;
in vec4 v_extra;
in vec4 v_light_pos;
in vec3 v_local_pos;

out vec4 frag_color;

uniform vec3 u_cam_pos;
uniform vec3 u_sun_dir;
uniform vec3 u_sun_color;
uniform vec3 u_sky_ambient;
uniform vec3 u_ground_ambient;
uniform vec3 u_rim_color;
uniform vec3 u_fog_color;
uniform float u_fog_density;
uniform float u_time;
uniform float u_flash_hit;
uniform vec4 u_tint_override;
uniform float u_snow_amount;

uniform sampler2D u_shadow_map;

uniform int u_point_count;
uniform vec4 u_point_pos_radius[8];
uniform vec4 u_point_color_intensity[8];

float hash31(vec3 p) {
    p = fract(p * 0.1031);
    p += dot(p, p.yzx + 33.33);
    return fract((p.x + p.y) * p.z);
}

float value_noise(vec3 p) {
    vec3 i = floor(p);
    vec3 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    float n000 = hash31(i + vec3(0.0, 0.0, 0.0));
    float n100 = hash31(i + vec3(1.0, 0.0, 0.0));
    float n010 = hash31(i + vec3(0.0, 1.0, 0.0));
    float n110 = hash31(i + vec3(1.0, 1.0, 0.0));
    float n001 = hash31(i + vec3(0.0, 0.0, 1.0));
    float n101 = hash31(i + vec3(1.0, 0.0, 1.0));
    float n011 = hash31(i + vec3(0.0, 1.0, 1.0));
    float n111 = hash31(i + vec3(1.0, 1.0, 1.0));
    float nx00 = mix(n000, n100, f.x);
    float nx10 = mix(n010, n110, f.x);
    float nx01 = mix(n001, n101, f.x);
    float nx11 = mix(n011, n111, f.x);
    float nxy0 = mix(nx00, nx10, f.y);
    float nxy1 = mix(nx01, nx11, f.y);
    return mix(nxy0, nxy1, f.z);
}

float fbm(vec3 p) {
    float v = 0.0;
    float a = 0.5;
    for (int i = 0; i < 3; i++) {
        v += a * value_noise(p);
        p *= 2.03;
        a *= 0.5;
    }
    return v;
}

float calc_shadow(vec4 light_pos, vec3 N, vec3 L) {
    vec3 proj = light_pos.xyz / max(light_pos.w, 0.0001);
    proj = proj * 0.5 + 0.5;
    if (proj.z > 1.0 || proj.x < 0.0 || proj.x > 1.0 || proj.y < 0.0 || proj.y > 1.0) {
        return 1.0;
    }
    float bias = max(0.0022 * (1.0 - dot(N, L)), 0.0007);
    vec2 texel = 1.0 / vec2(textureSize(u_shadow_map, 0));
    float lit = 0.0;
    for (int x = -1; x <= 1; x++) {
        for (int y = -1; y <= 1; y++) {
            float d = texture(u_shadow_map, proj.xy + vec2(float(x), float(y)) * texel * 1.4).r;
            lit += (proj.z - bias <= d) ? 1.0 : 0.0;
        }
    }
    return lit / 9.0;
}

void main() {
    vec3 N = normalize(v_world_normal);
    vec3 V = normalize(u_cam_pos - v_world_pos);
    vec3 L = normalize(u_sun_dir);

    int mat_id = int(v_extra.w + 0.5);
    vec3 base = v_color.rgb;
    if (u_tint_override.a > 0.01) {
        base = mix(base, u_tint_override.rgb, u_tint_override.a);
    }

    float n_macro = fbm(v_world_pos * 0.28);
    float n_micro = value_noise(v_world_pos * 2.4);
    float spec_power = 24.0;
    float spec_strength = 0.12;
    float rim_strength = 0.52;

    if (mat_id == 0) {
        // Terrain: painterly grass/rock/sand detail + optional winter frost
        float slope = 1.0 - clamp(N.y, 0.0, 1.0);
        float grass_patch = smoothstep(0.32, 0.72, n_macro);
        base *= mix(0.86, 1.14, grass_patch);
        base *= mix(0.92, 1.06, n_micro);
        if (slope > 0.28) {
            vec3 cliff_col = vec3(0.24, 0.25, 0.28) * mix(0.85, 1.15, n_micro);
            base = mix(base, cliff_col, smoothstep(0.28, 0.55, slope));
        }
        if (u_snow_amount > 0.01) {
            float frost = smoothstep(0.22, 0.65, N.y) * u_snow_amount;
            float sparkle = step(0.92, value_noise(v_world_pos * 9.0));
            base = mix(base, vec3(0.88, 0.92, 0.98) + sparkle * 0.25, frost);
        }
        rim_strength = 0.22;
        spec_strength = 0.04;
    } else if (mat_id == 1) {
        // Nordic Timber / Ship Hull: wood grain & plank seams
        float grain = value_noise(vec3(v_local_pos.x * 3.0, v_local_pos.y * 14.0, v_local_pos.z * 3.0));
        float plank = smoothstep(0.03, 0.09, abs(fract(v_local_pos.y * 2.6) - 0.5));
        base *= mix(0.76, 1.12, grain) * mix(0.65, 1.0, plank);
        rim_strength = 0.35;
        spec_strength = 0.10;
    } else if (mat_id == 2) {
        // Basalt Stone / Hearth
        float cracks = abs(fbm(v_world_pos * 1.4) - 0.5) * 2.0;
        base *= mix(0.68, 1.15, smoothstep(0.06, 0.32, cracks));
        rim_strength = 0.30;
        spec_strength = 0.12;
    } else if (mat_id == 3) {
        // Anime Skin: soft subsurface wrap
        rim_strength = 0.45;
        spec_strength = 0.06;
    } else if (mat_id == 4) {
        // Tunic / Cloak / Sail cloth weave
        float weave = value_noise(v_local_pos * 18.0);
        base *= mix(0.90, 1.08, weave);
        rim_strength = 0.62;
        spec_strength = 0.08;
    } else if (mat_id == 5) {
        // Damascus Steel / Viking Armor & Blades
        float brushed = value_noise(vec3(v_local_pos.x * 20.0, v_local_pos.y * 4.0, v_local_pos.z * 20.0));
        base *= mix(0.88, 1.15, brushed);
        spec_power = 48.0;
        spec_strength = 0.95;
        rim_strength = 0.85;
    } else if (mat_id == 6) {
        // Foliage / Pine / Wheat Crops (translucent backlit glow)
        float leaf_var = value_noise(v_world_pos * 2.1);
        base *= mix(0.82, 1.22, leaf_var);
        rim_strength = 0.72;
        spec_strength = 0.05;
    } else if (mat_id == 7) {
        // HDR Emissive (Embers, Lanterns, Sun-gold accents)
        vec3 glow_col = base * 2.6;
        frag_color = vec4(glow_col, 1.0);
        return;
    } else if (mat_id == 8) {
        // Furrowed Farm Soil
        float furrow = sin(v_world_pos.x * 16.0) * 0.5 + 0.5;
        base *= mix(0.75, 1.10, furrow * 0.7 + n_micro * 0.3);
        rim_strength = 0.15;
        spec_strength = 0.16;
    }

    float ndl = dot(N, L);
    float shadow = calc_shadow(v_light_pos, N, L);

    // 3-band anime cel shading ramp (Wit / MAPPA style)
    float wrap = (mat_id == 3 || mat_id == 6) ? 0.18 : 0.0;
    float lit_val = clamp((ndl + wrap) * mix(0.28, 1.0, shadow), -1.0, 1.0);
    float band1 = smoothstep(-0.08, 0.06, lit_val);
    float band2 = smoothstep(0.38, 0.50, lit_val);
    float cel = 0.26 + 0.36 * band1 + 0.38 * band2;

    // Hemisphere ambient with subtle painterly warmth in shadows
    float hemi = N.y * 0.5 + 0.5;
    vec3 ambient = mix(u_ground_ambient, u_sky_ambient, hemi);
    // Tint shadow regions slightly toward cool indigo/amber depending on ambient
    vec3 shadow_tint = mix(ambient * 1.15, vec3(1.0), cel);
    vec3 direct_light = u_sun_color * (cel * 1.12);

    // Anime crisp specular highlight
    vec3 H = normalize(L + V);
    float spec_raw = pow(max(dot(N, H), 0.0), spec_power);
    float spec_cel = smoothstep(0.28, 0.42, spec_raw) * spec_strength * shadow;
    vec3 specular = u_sun_color * spec_cel;

    // Dramatic Anime Rim Light (Fresnel)
    float fresnel = pow(1.0 - max(dot(N, V), 0.0), 3.0);
    float rim_gate = smoothstep(0.25, 0.65, fresnel) * (0.35 + 0.65 * max(dot(N, L), 0.0));
    vec3 rim = u_rim_color * (rim_gate * rim_strength);

    // Translucent foliage backlight
    if (mat_id == 6) {
        float back = pow(max(dot(V, -L), 0.0), 2.5);
        rim += u_sun_color * base * back * 0.65;
    }

    vec3 color = base * (ambient * 0.55 + direct_light * shadow_tint) + specular + rim;

    // Dynamic flickering point lights (Village fires, braziers, hearth)
    for (int i = 0; i < u_point_count && i < 8; i++) {
        vec3 ppos = u_point_pos_radius[i].xyz;
        float pradius = u_point_pos_radius[i].w;
        vec3 pcol = u_point_color_intensity[i].rgb;
        float pint = u_point_color_intensity[i].a;
        vec3 to_l = ppos - v_world_pos;
        float dist = length(to_l);
        if (dist < pradius) {
            vec3 pl = to_l / max(dist, 0.001);
            float att = 1.0 - smoothstep(0.0, pradius, dist);
            att = att * att;
            float p_ndl = smoothstep(-0.05, 0.35, dot(N, pl));
            float p_rim = pow(1.0 - max(dot(N, V), 0.0), 2.5) * 0.45;
            color += base * pcol * pint * att * (0.25 + 0.95 * p_ndl);
            color += pcol * pint * att * p_rim;
        }
    }

    // Hit flash (impact juice)
    if (u_flash_hit > 0.01) {
        color = mix(color, vec3(2.2, 1.9, 1.5), clamp(u_flash_hit, 0.0, 1.0));
    }

    // Atmospheric distance + height fog + sun scattering
    float dist_cam = length(u_cam_pos - v_world_pos);
    float height_factor = exp(-max(v_world_pos.y, 0.0) * 0.035);
    float fog_amt = 1.0 - exp(-dist_cam * u_fog_density * (0.65 + 0.55 * height_factor));
    fog_amt = clamp(fog_amt, 0.0, 0.94);

    float sun_align = pow(max(dot(-V, L), 0.0), 6.0);
    vec3 scatter_fog = mix(u_fog_color, u_sun_color * 1.15, sun_align * 0.48);
    color = mix(color, scatter_fog, fog_amt);

    frag_color = vec4(color, v_color.a);
}
"#;

pub const OUTLINE_VERT: &str = r#"
#version 330 core
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_normal;
layout(location = 2) in vec4 a_color;
layout(location = 3) in vec4 a_extra;

uniform mat4 u_vp;
uniform mat4 u_model;
uniform mat3 u_normal_mat;
uniform vec3 u_cam_pos;
uniform float u_outline_width;
uniform float u_time;
uniform float u_wind_strength;

out float v_dist;

void main() {
    vec4 wp = u_model * vec4(a_pos, 1.0);
    float wind_w = a_extra.z;
    if (wind_w > 0.001) {
        float gust = sin(u_time * 2.4 + wp.x * 0.65 + wp.z * 0.45)
                   + 0.45 * cos(u_time * 4.3 + wp.x * 1.4 - wp.z * 1.1);
        wp.x += gust * wind_w * u_wind_strength * 0.18;
        wp.z += cos(u_time * 2.1 + wp.z * 0.7) * wind_w * u_wind_strength * 0.12;
        wp.y -= abs(gust) * wind_w * u_wind_strength * 0.03;
    }
    vec3 wn = normalize(u_normal_mat * a_normal);
    float dist = length(u_cam_pos - wp.xyz);
    v_dist = dist;
    float thickness = u_outline_width * clamp(dist * 0.085, 0.45, 2.2);
    wp.xyz += wn * thickness;
    gl_Position = u_vp * wp;
}
"#;

pub const OUTLINE_FRAG: &str = r#"
#version 330 core
in float v_dist;
out vec4 frag_color;

uniform vec3 u_outline_color;
uniform vec3 u_fog_color;
uniform float u_fog_density;

void main() {
    float fog_amt = clamp(1.0 - exp(-v_dist * u_fog_density * 0.8), 0.0, 0.92);
    vec3 col = mix(u_outline_color, u_fog_color, fog_amt);
    frag_color = vec4(col, 1.0);
}
"#;

pub const WATER_VERT: &str = r#"
#version 330 core
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_normal;
layout(location = 2) in vec4 a_color;
layout(location = 3) in vec4 a_extra;

uniform mat4 u_vp;
uniform mat4 u_model;
uniform float u_time;
uniform float u_storminess;
uniform vec3 u_boat_pos;

out vec3 v_world_pos;
out vec3 v_normal;
out float v_crest;
out float v_wake;

vec3 gerstner_wave(vec2 pos, vec2 dir, float steep, float wl, float spd, inout vec3 tang, inout vec3 bino) {
    float k = 6.2831853 / wl;
    float c = sqrt(9.8 / k) * spd;
    vec2 d = normalize(dir);
    float f = k * (dot(d, pos) - c * u_time);
    float a = steep / k;

    float cf = cos(f);
    float sf = sin(f);

    tang += vec3(
        -d.x * d.x * (steep * sf),
        d.x * (steep * cf),
        -d.x * d.y * (steep * sf)
    );
    bino += vec3(
        -d.x * d.y * (steep * sf),
        d.y * (steep * cf),
        -d.y * d.y * (steep * sf)
    );

    return vec3(d.x * (a * cf), a * sf, d.y * (a * cf));
}

void main() {
    vec4 base_wp = u_model * vec4(a_pos, 1.0);
    vec2 p = base_wp.xz;

    float amp = mix(0.22, 1.35, u_storminess);
    vec3 tang = vec3(1.0, 0.0, 0.0);
    vec3 bino = vec3(0.0, 0.0, 1.0);
    vec3 disp = vec3(0.0);

    disp += gerstner_wave(p, vec2(0.85, 0.42), 0.16 * amp, 22.0, 1.0, tang, bino);
    disp += gerstner_wave(p, vec2(-0.45, 0.88), 0.13 * amp, 14.0, 1.15, tang, bino);
    disp += gerstner_wave(p, vec2(0.25, -0.95), 0.10 * amp, 8.5, 1.25, tang, bino);
    disp += gerstner_wave(p, vec2(-0.90, -0.35), 0.07 * amp, 5.2, 1.35, tang, bino);

    vec3 wp = base_wp.xyz + disp;

    // Boat wake V-ripple around active sailing vessel
    float wake = 0.0;
    if (u_boat_pos.y > -50.0) {
        vec2 rel = wp.xz - u_boat_pos.xz;
        float bd = length(rel);
        if (bd < 28.0) {
            float ring = sin(bd * 2.2 - u_time * 7.0) * 0.5 + 0.5;
            float fade = (1.0 - smoothstep(2.0, 28.0, bd));
            wake = ring * fade;
            wp.y += wake * 0.14;
        }
    }

    v_world_pos = wp;
    v_normal = normalize(cross(bino, tang));
    v_crest = clamp(disp.y / max(0.35, amp * 0.9), 0.0, 1.0);
    v_wake = wake;
    gl_Position = u_vp * vec4(wp, 1.0);
}
"#;

pub const WATER_FRAG: &str = r#"
#version 330 core
in vec3 v_world_pos;
in vec3 v_normal;
in float v_crest;
in float v_wake;

out vec4 frag_color;

uniform vec3 u_cam_pos;
uniform vec3 u_sun_dir;
uniform vec3 u_sun_color;
uniform vec3 u_sky_top;
uniform vec3 u_sky_horizon;
uniform vec3 u_water_deep;
uniform vec3 u_water_shallow;
uniform vec3 u_fog_color;
uniform float u_fog_density;
uniform float u_time;
uniform float u_storminess;

float hash21(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

float noise2(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    float a = hash21(i);
    float b = hash21(i + vec2(1.0, 0.0));
    float c = hash21(i + vec2(0.0, 1.0));
    float d = hash21(i + vec2(1.0, 1.0));
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

void main() {
    vec3 N = normalize(v_normal);
    // Fine animated ripple perturbation
    float r1 = noise2(v_world_pos.xz * 0.85 + vec2(u_time * 0.65, u_time * 0.35));
    float r2 = noise2(v_world_pos.xz * 1.9 - vec2(u_time * 0.5, u_time * 0.8));
    N = normalize(N + vec3((r1 - 0.5) * 0.16, 0.0, (r2 - 0.5) * 0.16));

    vec3 V = normalize(u_cam_pos - v_world_pos);
    vec3 L = normalize(u_sun_dir);

    float fresnel = pow(1.0 - max(dot(N, V), 0.0), 4.0);
    fresnel = clamp(0.08 + 0.92 * fresnel, 0.0, 1.0);

    vec3 R = reflect(-V, N);
    vec3 sky_refl = mix(u_sky_horizon, u_sky_top, clamp(R.y * 0.8 + 0.15, 0.0, 1.0));

    // Anime quantized water depth & crest translucency
    float sss = pow(clamp(dot(V, -L + N * 0.4), 0.0, 1.0), 3.0) * (0.35 + 0.65 * v_crest);
    vec3 body_col = mix(u_water_deep, u_water_shallow, clamp(v_crest * 0.75 + sss * 0.65, 0.0, 1.0));

    vec3 col = mix(body_col, sky_refl, fresnel * 0.72);

    // Crisp sun specular glitter ribbon
    vec3 H = normalize(L + V);
    float sp = pow(max(dot(N, H), 0.0), 110.0);
    float sp_cel = smoothstep(0.18, 0.38, sp) * 1.85;
    col += u_sun_color * sp_cel;

    // Stylized anime seafoam crests & boat wake
    float foam_noise = noise2(v_world_pos.xz * 1.3 + vec2(u_time * 0.4, -u_time * 0.3));
    float foam_mask = smoothstep(0.62 - u_storminess * 0.22, 0.88, v_crest * 0.7 + foam_noise * 0.45);
    foam_mask = max(foam_mask, smoothstep(0.35, 0.78, v_wake));
    vec3 foam_col = mix(vec3(0.75, 0.86, 0.92), vec3(1.05, 1.07, 1.10), clamp(dot(N, L) * 0.5 + 0.5, 0.0, 1.0));
    col = mix(col, foam_col, foam_mask * 0.78);

    float dist_cam = length(u_cam_pos - v_world_pos);
    float fog_amt = clamp(1.0 - exp(-dist_cam * u_fog_density * 0.95), 0.0, 0.96);
    col = mix(col, u_fog_color, fog_amt);

    frag_color = vec4(col, 0.95);
}
"#;

pub const SKY_VERT: &str = r#"
#version 330 core
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_normal;
layout(location = 2) in vec4 a_color;
layout(location = 3) in vec4 a_extra;

uniform mat4 u_vp_rot_only;
out vec3 v_dir;

void main() {
    v_dir = a_pos;
    vec4 pos = u_vp_rot_only * vec4(a_pos, 1.0);
    gl_Position = pos.xyww;
}
"#;

pub const SKY_FRAG: &str = r#"
#version 330 core
in vec3 v_dir;
out vec4 frag_color;

uniform vec3 u_sun_dir;
uniform vec3 u_sun_color;
uniform vec3 u_sky_top;
uniform vec3 u_sky_mid;
uniform vec3 u_sky_horizon;
uniform float u_time;
uniform float u_cloud_cover;
uniform float u_storminess;
uniform float u_stars;
uniform float u_aurora;

float hash21(vec2 p) {
    p = fract(p * vec2(234.34, 435.345));
    p += dot(p, p + 34.23);
    return fract(p.x * p.y);
}

float noise2(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash21(i), hash21(i + vec2(1.0, 0.0)), f.x),
        mix(hash21(i + vec2(0.0, 1.0)), hash21(i + vec2(1.0, 1.0)), f.x),
        f.y
    );
}

float fbm2(vec2 p) {
    float v = 0.0;
    float a = 0.5;
    for (int i = 0; i < 4; i++) {
        v += a * noise2(p);
        p *= 2.07;
        a *= 0.5;
    }
    return v;
}

void main() {
    vec3 dir = normalize(v_dir);
    float y = clamp(dir.y, -0.2, 1.0);

    vec3 col = mix(u_sky_horizon, u_sky_mid, smoothstep(-0.02, 0.28, y));
    col = mix(col, u_sky_top, smoothstep(0.22, 0.85, y));

    vec3 L = normalize(u_sun_dir);
    float sun_dot = max(dot(dir, L), 0.0);

    // Anime sun disc + dramatic Mie halo
    float disc = smoothstep(0.9965, 0.9985, sun_dot) * (1.0 - u_storminess * 0.8);
    float halo = pow(sun_dot, 12.0) * 0.55 + pow(sun_dot, 64.0) * 0.9;
    col += u_sun_color * (disc * 2.8 + halo * (1.0 - u_storminess * 0.55));

    // Twinkling stars for night / aurora voyage
    if (u_stars > 0.01 && y > 0.03) {
        vec2 suv = dir.xz / (dir.y + 0.35) * 45.0;
        float st = hash21(floor(suv));
        float twinkle = 0.55 + 0.45 * sin(u_time * 3.0 + st * 60.0);
        if (st > 0.985) {
            col += vec3(0.95, 0.97, 1.1) * u_stars * twinkle * smoothstep(0.03, 0.25, y);
        }
    }

    // Shimmering Aurora Borealis curtains during 69-day ocean voyage
    if (u_aurora > 0.01 && y > 0.06) {
        vec2 auv = vec2(dir.x / (dir.y + 0.4), dir.z / (dir.y + 0.4));
        float wave = sin(auv.x * 3.2 + u_time * 0.35 + fbm2(auv * 2.0 + u_time * 0.08) * 3.0);
        float ribbon = smoothstep(0.35, 0.95, wave * 0.5 + 0.5) * smoothstep(0.06, 0.32, y) * (1.0 - smoothstep(0.55, 0.95, y));
        vec3 a_col = mix(vec3(0.12, 1.35, 0.65), vec3(0.55, 0.35, 1.25), smoothstep(0.15, 0.65, y));
        col += a_col * ribbon * u_aurora * 0.9;
    }

    // Painterly anime clouds
    if (y > 0.01 && u_cloud_cover > 0.01) {
        vec2 cuv = dir.xz / (y + 0.22) * 1.45 + vec2(u_time * 0.025, u_time * 0.012);
        float cn = fbm2(cuv);
        float thresh = mix(0.62, 0.32, u_cloud_cover);
        float c_alpha = smoothstep(thresh, thresh + 0.16, cn) * smoothstep(0.01, 0.18, y);
        vec3 cloud_lit = mix(u_sky_horizon * 1.15, u_sun_color * 0.95 + vec3(0.45), pow(sun_dot, 2.0));
        vec3 cloud_dark = mix(u_sky_top * 0.55, vec3(0.14, 0.16, 0.20), u_storminess);
        vec3 cloud_col = mix(cloud_dark, cloud_lit, smoothstep(0.35, 0.85, cn) * (1.0 - u_storminess * 0.65));
        col = mix(col, cloud_col, c_alpha * 0.88);
    }

    frag_color = vec4(col, 1.0);
}
"#;

pub const PARTICLE_VERT: &str = r#"
#version 330 core
layout(location = 0) in vec2 a_quad;
layout(location = 1) in vec3 a_world_pos;
layout(location = 2) in float a_size;
layout(location = 3) in vec4 a_color;

uniform mat4 u_vp;
uniform vec3 u_cam_right;
uniform vec3 u_cam_up;

out vec2 v_uv;
out vec4 v_color;

void main() {
    v_uv = a_quad * 0.5 + 0.5;
    v_color = a_color;
    vec3 wp = a_world_pos + (u_cam_right * a_quad.x + u_cam_up * a_quad.y) * a_size;
    gl_Position = u_vp * vec4(wp, 1.0);
}
"#;

pub const PARTICLE_FRAG: &str = r#"
#version 330 core
in vec2 v_uv;
in vec4 v_color;
out vec4 frag_color;

void main() {
    float d = length(v_uv - vec2(0.5)) * 2.0;
    float alpha = (1.0 - smoothstep(0.2, 1.0, d)) * v_color.a;
    if (alpha < 0.01) discard;
    frag_color = vec4(v_color.rgb, alpha);
}
"#;

pub const QUAD_VERT: &str = r#"
#version 330 core
layout(location = 0) in vec2 a_pos;
layout(location = 1) in vec2 a_uv;
out vec2 v_uv;

void main() {
    v_uv = a_uv;
    gl_Position = vec4(a_pos, 0.0, 1.0);
}
"#;

pub const BLOOM_EXTRACT_FRAG: &str = r#"
#version 330 core
in vec2 v_uv;
out vec4 frag_color;

uniform sampler2D u_hdr_tex;
uniform float u_threshold;

void main() {
    vec3 c = texture(u_hdr_tex, v_uv).rgb;
    float br = max(c.r, max(c.g, c.b));
    float soft = clamp((br - u_threshold + 0.15) / 0.30, 0.0, 1.0);
    float contrib = max(br - u_threshold, 0.0) + soft * 0.08;
    vec3 out_c = (br > 0.0001) ? c * (contrib / br) : vec3(0.0);
    frag_color = vec4(min(out_c, vec3(4.0)), 1.0);
}
"#;

pub const BLUR_FRAG: &str = r#"
#version 330 core
in vec2 v_uv;
out vec4 frag_color;

uniform sampler2D u_tex;
uniform vec2 u_dir;

void main() {
    vec2 texel = u_dir / vec2(textureSize(u_tex, 0));
    float w0 = 0.227027;
    float w1 = 0.1945946;
    float w2 = 0.1216216;
    float w3 = 0.054054;
    float w4 = 0.016216;

    vec3 res = texture(u_tex, v_uv).rgb * w0;
    res += texture(u_tex, v_uv + texel * 1.0).rgb * w1;
    res += texture(u_tex, v_uv - texel * 1.0).rgb * w1;
    res += texture(u_tex, v_uv + texel * 2.0).rgb * w2;
    res += texture(u_tex, v_uv - texel * 2.0).rgb * w2;
    res += texture(u_tex, v_uv + texel * 3.0).rgb * w3;
    res += texture(u_tex, v_uv - texel * 3.0).rgb * w3;
    res += texture(u_tex, v_uv + texel * 4.0).rgb * w4;
    res += texture(u_tex, v_uv - texel * 4.0).rgb * w4;
    frag_color = vec4(res, 1.0);
}
"#;

pub const COMPOSITE_FRAG: &str = r#"
#version 330 core
in vec2 v_uv;
out vec4 frag_color;

uniform sampler2D u_hdr_tex;
uniform sampler2D u_bloom_tex;
uniform float u_bloom_strength;
uniform float u_exposure;
uniform float u_vignette;
uniform float u_warmth;
uniform float u_time;

vec3 aces_filmic(vec3 x) {
    float a = 2.51;
    float b = 0.03;
    float c = 2.43;
    float d = 0.59;
    float e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), 0.0, 1.0);
}

float luma(vec3 c) {
    return dot(c, vec3(0.2126, 0.7152, 0.0722));
}

void main() {
    vec2 texel = 1.0 / vec2(textureSize(u_hdr_tex, 0));

    // Lightweight FXAA-style edge smoothing on HDR color
    vec3 c_m = texture(u_hdr_tex, v_uv).rgb;
    vec3 c_n = texture(u_hdr_tex, v_uv + vec2(0.0, texel.y)).rgb;
    vec3 c_s = texture(u_hdr_tex, v_uv - vec2(0.0, texel.y)).rgb;
    vec3 c_e = texture(u_hdr_tex, v_uv + vec2(texel.x, 0.0)).rgb;
    vec3 c_w = texture(u_hdr_tex, v_uv - vec2(texel.x, 0.0)).rgb;

    float lm = luma(c_m);
    float ln = luma(c_n);
    float ls = luma(c_s);
    float le = luma(c_e);
    float lw = luma(c_w);
    float edge_contrast = max(max(abs(ln - ls), abs(le - lw)), 0.0);
    vec3 hdr = mix(c_m, (c_m + c_n + c_s + c_e + c_w) * 0.2, smoothstep(0.14, 0.45, edge_contrast) * 0.45);

    vec3 bloom = texture(u_bloom_tex, v_uv).rgb;
    hdr += bloom * u_bloom_strength;
    hdr *= u_exposure;

    vec3 mapped = aces_filmic(hdr);

    // Vinland Saga anime color grading (rich contrast + golden/steel warmth)
    mapped = (mapped - 0.5) * 1.07 + 0.5;
    mapped.r += u_warmth * 0.03;
    mapped.b -= u_warmth * 0.025;
    mapped = clamp(mapped, 0.0, 1.0);

    // Vignette
    float d = distance(v_uv, vec2(0.5));
    float vig = 1.0 - smoothstep(0.38, 0.85, d) * u_vignette;
    mapped *= vig;

    // Subtle organic anime film grain
    float grain = fract(sin(dot(v_uv * 1000.0 + u_time * 17.0, vec2(12.9898, 78.233))) * 43758.5453);
    mapped += (grain - 0.5) * 0.015;

    // sRGB gamma
    mapped = pow(clamp(mapped, 0.0, 1.0), vec3(1.0 / 2.2));
    frag_color = vec4(mapped, 1.0);
}
"#;

pub const UI_VERT: &str = r#"
#version 330 core
layout(location = 0) in vec2 a_pos;
layout(location = 1) in vec2 a_uv;
layout(location = 2) in vec4 a_color;
layout(location = 3) in float a_mode;

uniform vec2 u_screen_size;

out vec2 v_uv;
out vec4 v_color;
out float v_mode;

void main() {
    vec2 ndc = (a_pos / u_screen_size) * 2.0 - 1.0;
    ndc.y = -ndc.y;
    gl_Position = vec4(ndc, 0.0, 1.0);
    v_uv = a_uv;
    v_color = a_color;
    v_mode = a_mode;
}
"#;

pub const UI_FRAG: &str = r#"
#version 330 core
in vec2 v_uv;
in vec4 v_color;
in float v_mode;
out vec4 frag_color;

uniform sampler2D u_font_tex;

void main() {
    if (v_mode > 0.5 && v_mode < 1.5) {
        float a = texture(u_font_tex, v_uv).r;
        frag_color = vec4(v_color.rgb, v_color.a * a);
    } else if (v_mode >= 1.5) {
        // Stylized circular/rounded portrait emblem badge
        vec2 p = v_uv * 2.0 - 1.0;
        float r = length(p);
        float mask = 1.0 - smoothstep(0.92, 1.0, r);
        float ring = smoothstep(0.76, 0.84, r) * (1.0 - smoothstep(0.92, 0.99, r));
        vec3 col = mix(v_color.rgb, vec3(0.92, 0.76, 0.38), ring);
        frag_color = vec4(col, v_color.a * mask);
    } else {
        frag_color = v_color;
    }
}
"#;
