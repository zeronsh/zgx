struct Vertex {
    float4 rect : LOC0;
    float4 uv : LOC1;
    float4 color : LOC2;
    float4 fade : LOC3;
    float4 options : LOC4;
    float4 shape : LOC5;
    float4 border : LOC6;
    float4 mask : LOC7;
};

struct Out {
    float4 position : SV_Position;
    float2 uv : LOC0;
    nointerpolation float4 color : LOC1;
    float2 point_ : LOC2;
    nointerpolation float4 fade : LOC3;
    nointerpolation float4 options : LOC4;
    nointerpolation float4 shape : LOC5;
    nointerpolation float4 border : LOC6;
    nointerpolation float4 mask : LOC7;
};

struct Region {
    float4 round0_;
    float4 radii0_;
    float4 round1_;
    float4 radii1_;
    float4 fade_box;
    float4 fade;
    float4 color0_;
    float4 color1_;
    float4 color2_;
    float4 tint;
};

struct Both {
    float4 retained : LOC0;
    float4 drawable : LOC1;
};

cbuffer viewport : register(b0) { float4 viewport; }
Texture2D<float4> atlas : register(t0);
ByteAddressBuffer regions : register(t1);
SamplerState tex_sampler : register(s0);
Texture2D<float4> zgx_behind : register(t2);

struct VertexOutput_vs {
    float2 uv : LOC0;
    nointerpolation float4 color_1 : LOC1;
    float2 point_ : LOC2;
    nointerpolation float4 fade : LOC3;
    nointerpolation float4 options : LOC4;
    nointerpolation float4 shape : LOC5;
    nointerpolation float4 border : LOC6;
    nointerpolation float4 mask : LOC7;
    float4 position_3 : SV_Position;
};

struct FragmentInput_zgx_blended {
    float2 uv_1 : LOC0;
    nointerpolation float4 color_2 : LOC1;
    float2 point_1 : LOC2;
    nointerpolation float4 fade_1 : LOC3;
    nointerpolation float4 options_1 : LOC4;
    nointerpolation float4 shape_1 : LOC5;
    nointerpolation float4 border_1 : LOC6;
    nointerpolation float4 mask_1 : LOC7;
    float4 position_4 : SV_Position;
};

float firmness(float options_y, float3 text)
{
    bool local_1 = (bool)0;

    if (!((options_y < 1.1))) {
        local_1 = (options_y > 1.5);
    } else {
        local_1 = true;
    }
    bool _e10 = local_1;
    if (_e10) {
        return 0.0;
    }
    return saturate((dot(text, float3(0.2126, 0.7152, 0.0722)) * 2.0));
}

float firm(float a, float k)
{
    return (a + (((k * 0.67) * a) * (1.0 - a)));
}

float2 ZeroValuefloat2() {
    return (float2)0;
}

float rounded(float4 b, float4 r, float feather, float2 p_1)
{
    if ((b.z < 0.0)) {
        return 1.0;
    }
    float2 half_ = (b.zw * 0.5);
    float2 q = ((p_1 - b.xy) - half_);
    float radius = ((q.y < 0.0) ? ((q.x > 0.0) ? r.y : r.x) : ((q.x > 0.0) ? r.z : r.w));
    float2 d_1 = ((abs(q) - half_) + (radius).xx);
    float sdf = ((length(max(d_1, ZeroValuefloat2())) + min(max(d_1.x, d_1.y), 0.0)) - radius);
    if ((feather > 0.0)) {
        float t = saturate((-(sdf) / feather));
        return ((t * t) * (3.0 - (2.0 * t)));
    }
    float _e58 = viewport.z;
    return saturate((0.5 - (sdf * _e58)));
}

uint naga_f2u32(float value) {
    return uint(clamp(value, 0.0, 4294967000.0));
}

Region ConstructRegion(float4 arg0, float4 arg1, float4 arg2, float4 arg3, float4 arg4, float4 arg5, float4 arg6, float4 arg7, float4 arg8, float4 arg9) {
    Region ret = (Region)0;
    ret.round0_ = arg0;
    ret.radii0_ = arg1;
    ret.round1_ = arg2;
    ret.radii1_ = arg3;
    ret.fade_box = arg4;
    ret.fade = arg5;
    ret.color0_ = arg6;
    ret.color1_ = arg7;
    ret.color2_ = arg8;
    ret.tint = arg9;
    return ret;
}

float4 tinted(float index, float4 premultiplied)
{
    bool local_2 = (bool)0;

    if ((index < 0.5)) {
        return premultiplied;
    }
    Region g = ConstructRegion(asfloat(regions.Load4((naga_f2u32(index) - 1u)*160+0)), asfloat(regions.Load4((naga_f2u32(index) - 1u)*160+16)), asfloat(regions.Load4((naga_f2u32(index) - 1u)*160+32)), asfloat(regions.Load4((naga_f2u32(index) - 1u)*160+48)), asfloat(regions.Load4((naga_f2u32(index) - 1u)*160+64)), asfloat(regions.Load4((naga_f2u32(index) - 1u)*160+80)), asfloat(regions.Load4((naga_f2u32(index) - 1u)*160+96)), asfloat(regions.Load4((naga_f2u32(index) - 1u)*160+112)), asfloat(regions.Load4((naga_f2u32(index) - 1u)*160+128)), asfloat(regions.Load4((naga_f2u32(index) - 1u)*160+144)));
    if (!((g.tint.x < 0.5))) {
        local_2 = (premultiplied.w <= 0.0);
    } else {
        local_2 = true;
    }
    bool _e21 = local_2;
    if (_e21) {
        return premultiplied;
    }
    float4 c_5 = float4((premultiplied.xyz / (premultiplied.w).xxx), 1.0);
    float3 rgb_1 = saturate(float3(dot(g.color0_, c_5), dot(g.color1_, c_5), dot(g.color2_, c_5)));
    return float4((rgb_1 * premultiplied.w), premultiplied.w);
}

float4 ZeroValuefloat4() {
    return (float4)0;
}

float faded(float4 b_1, float4 f, float2 p_2)
{
    float4 t_1 = saturate((float4((p_2.y - b_1.y), (b_1.z - p_2.x), (b_1.w - p_2.y), (p_2.x - b_1.x)) / f));
    float4 k_2 = ((f > ZeroValuefloat4()) ? ((t_1 * t_1) * ((3.0).xxxx - (2.0 * t_1))) : (1.0).xxxx);
    return (((k_2.x * k_2.y) * k_2.z) * k_2.w);
}

float region(float index_1, float2 position_1)
{
    float k_1 = (float)0;

    Region g_1 = ConstructRegion(asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+0)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+16)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+32)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+48)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+64)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+80)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+96)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+112)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+128)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+144)));
    float _e10 = viewport.z;
    float2 p_3 = (position_1 / (_e10).xx);
    const float _e17 = rounded(g_1.round0_, g_1.radii0_, g_1.tint.y, p_3);
    const float _e22 = rounded(g_1.round1_, g_1.radii1_, g_1.tint.z, p_3);
    k_1 = (_e17 * _e22);
    float _e25 = k_1;
    const float _e28 = faded(g_1.fade_box, g_1.fade, p_3);
    k_1 = (_e25 * _e28);
    if ((g_1.tint.w > 0.5)) {
        Region o_1 = ConstructRegion(asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+0)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+16)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+32)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+48)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+64)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+80)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+96)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+112)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+128)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+144)));
        float _e42 = k_1;
        const float _e45 = faded(o_1.fade_box, o_1.fade, p_3);
        k_1 = (_e42 * _e45);
    }
    float _e47 = k_1;
    return _e47;
}

float shadow_outside(Out v_1)
{
    float spread = v_1.mask.y;
    float4 box_1 = float4(((v_1.fade.xy - v_1.uv) + (spread).xx), (v_1.fade.zw - ((2.0 * spread)).xx));
    float4 radii = ((v_1.border > ZeroValuefloat4()) ? (v_1.border - (spread).xxxx) : (v_1.shape.x).xxxx);
    const float _e29 = rounded(box_1, radii, 0.0, v_1.point_);
    return (1.0 - _e29);
}

float2 centred(float2 at, float4 box)
{
    float _e9 = viewport.z;
    float _e20 = viewport.z;
    return ((at - (round((((box.xy + (box.zw * 0.5)) * _e9) * 64.0)) / (64.0).xx)) / (_e20).xx);
}

float3 ZeroValuefloat3() {
    return (float3)0;
}

uint2 NagaDimensions2D(Texture2D<float4> tex)
{
    uint4 ret;
    tex.GetDimensions(0, ret.x, ret.y, ret.z);
    return ret.xy;
}

float4 shade_texel(Out input_1, float4 given, bool has_texel, bool tiles)
{
    Out v_2 = (Out)0;
    float4 color = (float4)0;
    bool local_3 = (bool)0;
    bool local_4 = (bool)0;
    float corner = (float)0;
    bool local_5 = (bool)0;
    bool local_6 = (bool)0;
    bool local_7 = (bool)0;
    bool local_8 = (bool)0;
    bool premultiplied_1 = false;
    float3 rgb = ZeroValuefloat3();
    float scale = 1.0;
    float4 tex = (float4)0;

    v_2 = input_1;
    float _e7 = v_2.options.z;
    if ((_e7 < 0.5)) {
        float4 _e12 = v_2.position;
        float _e16 = viewport.z;
        v_2.point_ = (_e12.xy / (_e16).xx);
    }
    float4 _e20 = v_2.color;
    color = _e20;
    float _e24 = v_2.options.z;
    if ((_e24 < 0.5)) {
        float _e31 = v_2.shape.w;
        if (!((_e31 > 0.5))) {
            float _e39 = v_2.shape.z;
            local_4 = (_e39 > 0.0);
        } else {
            local_4 = true;
        }
        bool _e43 = local_4;
        local_3 = _e43;
    } else {
        local_3 = false;
    }
    bool _e45 = local_3;
    if (_e45) {
        float4 _e47 = v_2.position;
        float4 _e50 = v_2.fade;
        const float2 _e51 = centred(_e47.xy, _e50);
        bool right = (_e51.x > 0.0);
        bool bottom = (_e51.y > 0.0);
        float _e60 = v_2.shape.x;
        corner = _e60;
        float _e64 = v_2.options.w;
        if ((_e64 > 0.5)) {
            float _e69 = v_2.border.x;
            float _e72 = v_2.border.y;
            float _e76 = v_2.border.w;
            float _e79 = v_2.border.z;
            corner = (bottom ? (right ? _e79 : _e76) : (right ? _e72 : _e69));
        }
        float _e82 = corner;
        float _e86 = v_2.fade.z;
        float _e89 = v_2.fade.w;
        float radius_1 = clamp(_e82, 0.0, (min(_e86, _e89) * 0.5));
        float4 _e96 = v_2.fade;
        float2 q_1 = (abs(_e51) - ((_e96.zw * 0.5) - (radius_1).xx));
        if (tiles) {
            float _e107 = v_2.shape.y;
            local_5 = (_e107 > 0.0);
        } else {
            local_5 = false;
        }
        bool _e111 = local_5;
        if (_e111) {
            float _e116 = v_2.shape.z;
            local_6 = (_e116 > 0.0);
        } else {
            local_6 = false;
        }
        bool _e120 = local_6;
        if (_e120) {
            float _e125 = v_2.shape.w;
            local_7 = (_e125 < 1.5);
        } else {
            local_7 = false;
        }
        bool _e129 = local_7;
        if (_e129) {
            float _e131 = color.w;
            Out _e132 = v_2;
            const float _e133 = shadow_outside(_e132);
            float _e141 = v_2.shape.y;
            float _e148 = v_2.shape.z;
            float _e156 = v_2.shape.z;
            float _e164 = v_2.shape.y;
            float4 _e168 = v_2.options;
            float4 _e176 = atlas.SampleLevel(tex_sampler, ((((float2(float(right), float(bottom)) * (_e141 + 1.0)) + (saturate(((((radius_1 + (4.0 * _e148))).xx - q_1) / ((radius_1 + (8.0 * _e156))).xx)) * _e164)) - _e168.xy) / float2(NagaDimensions2D(atlas))), 0.0);
            color.w = (_e131 * (_e133 * dot(_e176.wy, float2(0.99610895, 0.0038910506))));
        } else {
            float2 outside = max(q_1, ZeroValuefloat2());
            float reach = length(outside);
            float distance_ = ((reach + min(max(q_1.x, q_1.y), 0.0)) - radius_1);
            float2 gradient = ((reach > 0.0) ? (outside / (max(reach, 1e-20)).xx) : ((q_1.x > q_1.y) ? float2(1.0, 0.0) : float2(0.0, 1.0)));
            float _e213 = viewport.z;
            float2 slope = (gradient / (_e213).xx);
            float _e218 = v_2.shape.y;
            if ((_e218 < 0.0)) {
                float _e223 = v_2.shape.x;
                uint a_1 = naga_f2u32(_e223);
                float _e227 = v_2.shape.z;
                uint b_2 = naga_f2u32(_e227);
                float4 sides = (float4(float((a_1 & 4095u)), float((a_1 >> 12u)), float((b_2 & 4095u)), float((b_2 >> 12u))) / (16.0).xxxx);
                float across = (right ? sides.y : sides.w);
                float down = (bottom ? sides.z : sides.x);
                float4 _e252 = v_2.fade;
                float4 _e257 = v_2.fade;
                float4 box_2 = float4((_e252.xy + sides.wx), max(((_e257.zw - sides.wx) - sides.yz), ZeroValuefloat2()));
                float inner_radius = clamp((radius_1 - ((across + down) * 0.5)), 0.0, (min(box_2.z, box_2.w) * 0.5));
                float4 _e278 = v_2.position;
                const float2 _e280 = centred(_e278.xy, box_2);
                float2 iq = (abs(_e280) - ((box_2.zw * 0.5) - (inner_radius).xx));
                float inside = ((length(max(iq, ZeroValuefloat2())) + min(max(iq.x, iq.y), 0.0)) - inner_radius);
                float _e301 = viewport.z;
                float aa = (1.0 / _e301);
                if ((box_2.z > 0.0)) {
                    local_8 = (box_2.w > 0.0);
                } else {
                    local_8 = false;
                }
                bool _e317 = local_8;
                float hollow = (_e317 ? saturate((0.5 - (inside / aa))) : 0.0);
                float _e320 = color.w;
                color.w = (_e320 * max((saturate((0.5 - (distance_ / aa))) - hollow), 0.0));
            } else {
                float _e331 = v_2.shape.z;
                if ((_e331 > 0.0)) {
                    float _e336 = v_2.shape.w;
                    if ((_e336 < 1.5)) {
                        float _e340 = color.w;
                        Out _e341 = v_2;
                        const float _e342 = shadow_outside(_e341);
                        color.w = (_e340 * _e342);
                    }
                    float _e346 = v_2.shape.z;
                    float x = (distance_ / (_e346 * 1.4142135));
                    float x2_ = (x * x);
                    float e = (sign(x) * sqrt((1.0 - exp(((-(x2_) * (1.2732395 + (0.147 * x2_))) / (1.0 + (0.147 * x2_)))))));
                    float _e369 = color.w;
                    color.w = (_e369 * (0.5 - (0.5 * e)));
                } else {
                    float dx = slope.x;
                    float dy = slope.y;
                    float _e380 = viewport.z;
                    float _e390 = viewport.z;
                    float aa_1 = max(((radius_1 <= 0.0) ? max(dx, dy) : (1.0 / _e380)), min(0.5, (1.0 / _e390)));
                    float outer = saturate((0.5 - (distance_ / aa_1)));
                    float _e401 = v_2.shape.y;
                    float inner = saturate((0.5 - ((distance_ + _e401) / aa_1)));
                    float _e408 = v_2.border.w;
                    float ba = (_e408 * (outer - inner));
                    float _e412 = color.w;
                    float fa = (_e412 * (outer - ba));
                    float alpha = (ba + fa);
                    float4 _e418 = v_2.border;
                    float4 _e421 = color;
                    float3 rgb_2 = ((alpha > 0.0) ? (((_e418.xyz * ba) + (_e421.xyz * fa)) / (max(alpha, 1e-5)).xxx) : ZeroValuefloat3());
                    color = float4(rgb_2, alpha);
                }
            }
        }
    }
    float _e441 = v_2.options.y;
    if ((_e441 > 0.5)) {
        tex = given;
        if (!(has_texel)) {
            float2 _e449 = v_2.uv;
            float4 _e451 = atlas.SampleBias(tex_sampler, _e449, -0.5);
            tex = _e451;
        }
        float _e454 = v_2.options.y;
        if ((_e454 > 1.5)) {
            premultiplied_1 = true;
            float4 _e458 = color;
            float4 _e460 = tex;
            float _e464 = color.w;
            rgb = ((_e458.xyz * _e460.xyz) * _e464);
            float _e468 = color.w;
            float _e470 = tex.w;
            color.w = (_e468 * _e470);
        } else {
            float4 _e472 = color;
            float4 _e474 = tex;
            float _e478 = color.w;
            float _e480 = tex.w;
            float _e483 = v_2.options.y;
            float4 _e484 = color;
            const float _e486 = firmness(_e483, _e484.xyz);
            const float _e487 = firm(_e480, _e486);
            color = float4((_e472.xyz * _e474.xyz), (_e478 * _e487));
        }
    }
    float _e492 = v_2.options.x;
    if ((_e492 > 0.0)) {
        float2 _e496 = v_2.point_;
        float4 _e498 = v_2.fade;
        float4 _e502 = v_2.fade;
        float4 _e505 = v_2.fade;
        float2 _e509 = v_2.point_;
        float2 distance_1 = min((_e496 - _e498.xy), ((_e502.xy + _e505.zw) - _e509));
        float _e517 = v_2.options.x;
        float f_1 = saturate((min(distance_1.x, distance_1.y) / _e517));
        float _e521 = color.w;
        color.w = (_e521 * f_1);
        float _e523 = scale;
        scale = (_e523 * f_1);
    }
    float _e527 = v_2.mask.x;
    if ((_e527 > 0.5)) {
        float _e532 = v_2.mask.x;
        float4 _e534 = v_2.position;
        const float _e536 = region(_e532, _e534.xy);
        float _e538 = color.w;
        color.w = (_e538 * _e536);
        float _e540 = scale;
        scale = (_e540 * _e536);
    }
    float _e544 = v_2.mask.x;
    float4 _e545 = color;
    float _e548 = color.w;
    float _e551 = color.w;
    float3 _e553 = rgb;
    float _e554 = scale;
    float _e557 = color.w;
    bool _e559 = premultiplied_1;
    const float4 _e561 = tinted(_e544, (_e559 ? float4((_e553 * _e554), _e557) : float4((_e545.xyz * _e548), _e551)));
    return _e561;
}

float4 shade(Out input_2)
{
    const float4 _e4 = shade_texel(input_2, ZeroValuefloat4(), false, true);
    return _e4;
}

float zgx_lum(float3 c)
{
    return dot(c, float3(0.3, 0.59, 0.11));
}

float3 zgx_clip_color(float3 c_1)
{
    float3 o = (float3)0;

    const float _e1 = zgx_lum(c_1);
    float n = min(min(c_1.x, c_1.y), c_1.z);
    float x_1 = max(max(c_1.x, c_1.y), c_1.z);
    o = c_1;
    if ((n < 0.0)) {
        float3 _e15 = o;
        o = ((_e1).xxx + (((_e15 - (_e1).xxx) * _e1) / (max((_e1 - n), 1e-6)).xxx));
    }
    if ((x_1 > 1.0)) {
        float3 _e28 = o;
        o = ((_e1).xxx + (((_e28 - (_e1).xxx) * (1.0 - _e1)) / (max((x_1 - _e1), 1e-6)).xxx));
    }
    float3 _e41 = o;
    return _e41;
}

float3 zgx_set_lum(float3 c_2, float l)
{
    const float _e2 = zgx_lum(c_2);
    const float3 _e6 = zgx_clip_color((c_2 + ((l - _e2)).xxx));
    return _e6;
}

float zgx_sat(float3 c_3)
{
    return (max(max(c_3.x, c_3.y), c_3.z) - min(min(c_3.x, c_3.y), c_3.z));
}

float3 zgx_set_sat(float3 c_4, float s)
{
    float n_1 = min(min(c_4.x, c_4.y), c_4.z);
    float x_2 = max(max(c_4.x, c_4.y), c_4.z);
    if ((x_2 <= n_1)) {
        return (0.0).xxx;
    }
    return (((c_4 - (n_1).xxx) * s) / ((x_2 - n_1)).xxx);
}

float3 zgx_hard_light(float3 cb, float3 cs)
{
    float3 multiply = ((cb * 2.0) * cs);
    float3 screen = ((cb + ((2.0 * cs) - (1.0).xxx)) - (cb * ((2.0 * cs) - (1.0).xxx)));
    return ((cs <= (0.5).xxx) ? multiply : screen);
}

float3 zgx_soft_light(float3 cb_1, float3 cs_1)
{
    float3 d_2 = ((cb_1 <= (0.25).xxx) ? (((((16.0 * cb_1) - (12.0).xxx) * cb_1) + (4.0).xxx) * cb_1) : sqrt(cb_1));
    return ((cs_1 <= (0.5).xxx) ? (cb_1 - ((((1.0).xxx - (2.0 * cs_1)) * cb_1) * ((1.0).xxx - cb_1))) : (cb_1 + (((2.0 * cs_1) - (1.0).xxx) * (d_2 - cb_1))));
}

float zgx_dodge(float cb_2, float cs_2)
{
    if ((cb_2 <= 0.0)) {
        return 0.0;
    }
    if ((cs_2 >= 1.0)) {
        return 1.0;
    }
    return min(1.0, (cb_2 / (1.0 - cs_2)));
}

float zgx_burn(float cb_3, float cs_3)
{
    if ((cb_3 >= 1.0)) {
        return 1.0;
    }
    if ((cs_3 <= 0.0)) {
        return 0.0;
    }
    return (1.0 - min(1.0, ((1.0 - cb_3) / cs_3)));
}

float3 zgx_mix(float3 cb_4, float3 cs_4, uint mode)
{
    switch(mode) {
        case 1u: {
            return (cb_4 * cs_4);
        }
        case 2u: {
            return ((cb_4 + cs_4) - (cb_4 * cs_4));
        }
        case 3u: {
            const float3 _e7 = zgx_hard_light(cs_4, cb_4);
            return _e7;
        }
        case 4u: {
            return min(cb_4, cs_4);
        }
        case 5u: {
            return max(cb_4, cs_4);
        }
        case 6u: {
            const float _e12 = zgx_dodge(cb_4.x, cs_4.x);
            const float _e15 = zgx_dodge(cb_4.y, cs_4.y);
            const float _e18 = zgx_dodge(cb_4.z, cs_4.z);
            return float3(_e12, _e15, _e18);
        }
        case 7u: {
            const float _e22 = zgx_burn(cb_4.x, cs_4.x);
            const float _e25 = zgx_burn(cb_4.y, cs_4.y);
            const float _e28 = zgx_burn(cb_4.z, cs_4.z);
            return float3(_e22, _e25, _e28);
        }
        case 8u: {
            const float3 _e30 = zgx_hard_light(cb_4, cs_4);
            return _e30;
        }
        case 9u: {
            const float3 _e31 = zgx_soft_light(cb_4, cs_4);
            return _e31;
        }
        case 10u: {
            return abs((cb_4 - cs_4));
        }
        case 11u: {
            return ((cb_4 + cs_4) - ((2.0 * cb_4) * cs_4));
        }
        case 12u: {
            const float _e39 = zgx_sat(cb_4);
            const float3 _e40 = zgx_set_sat(cs_4, _e39);
            const float _e41 = zgx_lum(cb_4);
            const float3 _e42 = zgx_set_lum(_e40, _e41);
            return _e42;
        }
        case 13u: {
            const float _e43 = zgx_sat(cs_4);
            const float3 _e44 = zgx_set_sat(cb_4, _e43);
            const float _e45 = zgx_lum(cb_4);
            const float3 _e46 = zgx_set_lum(_e44, _e45);
            return _e46;
        }
        case 14u: {
            const float _e47 = zgx_lum(cb_4);
            const float3 _e48 = zgx_set_lum(cs_4, _e47);
            return _e48;
        }
        case 15u: {
            const float _e49 = zgx_lum(cs_4);
            const float3 _e50 = zgx_set_lum(cb_4, _e49);
            return _e50;
        }
        default: {
            return cs_4;
        }
    }
}

float4 zgx_blend(float4 s_1, float4 d, uint mode_1)
{
    float3 cs_5 = ((s_1.w > 0.0) ? (s_1.xyz / (s_1.w).xxx) : (0.0).xxx);
    float3 cb_5 = ((d.w > 0.0) ? (d.xyz / (d.w).xxx) : (0.0).xxx);
    const float3 _e23 = zgx_mix(cb_5, cs_5, mode_1);
    float3 mixed = clamp(_e23, (0.0).xxx, (1.0).xxx);
    return float4(((((1.0 - d.w) * s_1.xyz) + ((1.0 - s_1.w) * d.xyz)) + ((s_1.w * d.w) * mixed)), ((s_1.w + d.w) - (s_1.w * d.w)));
}

int2 naga_f2i32(float2 value) {
    return int2(clamp(value, -2147483600.0, 2147483500.0));
}

float4 zgx_beneath(float4 position_2)
{
    float4 _e5 = zgx_behind.Load(int3(naga_f2i32(position_2.xy), int(0)));
    return _e5;
}

Out ConstructOut(float4 arg0, float2 arg1, float4 arg2, float2 arg3, float4 arg4, float4 arg5, float4 arg6, float4 arg7, float4 arg8) {
    Out ret = (Out)0;
    ret.position = arg0;
    ret.uv = arg1;
    ret.color = arg2;
    ret.point_ = arg3;
    ret.fade = arg4;
    ret.options = arg5;
    ret.shape = arg6;
    ret.border = arg7;
    ret.mask = arg8;
    return ret;
}

VertexOutput_vs vs(Vertex v, uint i : SV_VertexID)
{
    float2 p = (float2)0;
    float2 along = (float2)0;
    bool local = (bool)0;
    float2 position = (float2)0;
    float w = 1.0;

    float2 corner_1 = float2(float((i & 1u)), float((i >> 1u)));
    p = (v.rect.xy + (corner_1 * v.rect.zw));
    along = corner_1;
    if ((v.options.z < 0.5)) {
        local = (v.shape.w > 0.5);
    } else {
        local = false;
    }
    bool _e28 = local;
    if (_e28) {
        float s_2 = viewport.z;
        float2 _e32 = p;
        float2 _e33 = p;
        float2 _e41 = p;
        float2 _e49 = p;
        float2 _e57 = p;
        float2 out_ = ((_e57 == v.fade.xy) ? (floor(((_e49 * s_2) + (0.001).xx)) / (s_2).xx) : ((_e41 == (v.fade.xy + v.fade.zw)) ? (ceil(((_e33 * s_2) - (0.001).xx)) / (s_2).xx) : _e32));
        float2 _e68 = p;
        along = ((out_ != _e68) ? ((out_ - v.rect.xy) / v.rect.zw) : corner_1);
        p = out_;
    }
    float2 _e71 = p;
    position = _e71;
    if ((v.options.z > 0.5)) {
        float2 _e79 = p;
        float2 _e86 = p;
        position = float2((dot(v.shape.xy, _e79) + v.border.x), (dot(v.shape.zw, _e86) + v.border.y));
    }
    if ((v.options.z > 1.5)) {
        float2 _e100 = p;
        w = max((dot(v.border.zw, _e100) + 1.0), 0.0001);
    }
    float _e107 = position.x;
    float _e110 = viewport.x;
    float _e114 = w;
    float _e116 = w;
    float _e118 = position.y;
    float _e121 = viewport.y;
    float _e127 = w;
    float2 _e131 = along;
    float2 _e137 = p;
    const Out out_1 = ConstructOut(float4((((_e107 / _e110) * 2.0) - _e114), (_e116 - ((_e118 / _e121) * 2.0)), 0.0, _e127), (v.uv.xy + (_e131 * v.uv.zw)), v.color, _e137, v.fade, v.options, v.shape, v.border, v.mask);
    const VertexOutput_vs out_1_ = { out_1.uv, out_1.color, out_1.point_, out_1.fade, out_1.options, out_1.shape, out_1.border, out_1.mask, out_1.position };
    return out_1_;
}

float4 zgx_blended(FragmentInput_zgx_blended fragmentinput_zgx_blended) : SV_Target0
{
    Out input = { fragmentinput_zgx_blended.position_4, fragmentinput_zgx_blended.uv_1, fragmentinput_zgx_blended.color_2, fragmentinput_zgx_blended.point_1, fragmentinput_zgx_blended.fade_1, fragmentinput_zgx_blended.options_1, fragmentinput_zgx_blended.shape_1, fragmentinput_zgx_blended.border_1, fragmentinput_zgx_blended.mask_1 };
    const float4 _e1 = shade(input);
    const float4 _e3 = zgx_beneath(input.position);
    const float4 _e7 = zgx_blend(_e1, _e3, naga_f2u32(input.mask.z));
    return _e7;
}
