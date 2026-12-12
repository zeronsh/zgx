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

struct VertexOutput_vs {
    float2 uv : LOC0;
    nointerpolation float4 color_1 : LOC1;
    float2 point_ : LOC2;
    nointerpolation float4 fade : LOC3;
    nointerpolation float4 options : LOC4;
    nointerpolation float4 shape : LOC5;
    nointerpolation float4 border : LOC6;
    nointerpolation float4 mask : LOC7;
    float4 position_2 : SV_Position;
};

struct FragmentInput_zgx_image_effect {
    float2 uv_1 : LOC0;
    nointerpolation float4 color_2 : LOC1;
    float2 point_1 : LOC2;
    nointerpolation float4 fade_1 : LOC3;
    nointerpolation float4 options_1 : LOC4;
    nointerpolation float4 shape_1 : LOC5;
    nointerpolation float4 border_1 : LOC6;
    nointerpolation float4 mask_1 : LOC7;
    float4 position_3 : SV_Position;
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
    float2 d = ((abs(q) - half_) + (radius).xx);
    float sdf = ((length(max(d, ZeroValuefloat2())) + min(max(d.x, d.y), 0.0)) - radius);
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
    float4 c_1 = float4((premultiplied.xyz / (premultiplied.w).xxx), 1.0);
    float3 rgb_1 = saturate(float3(dot(g.color0_, c_1), dot(g.color1_, c_1), dot(g.color2_, c_1)));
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
        Region o = ConstructRegion(asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+0)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+16)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+32)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+48)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+64)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+80)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+96)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+112)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+128)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+144)));
        float _e42 = k_1;
        const float _e45 = faded(o.fade_box, o.fade, p_3);
        k_1 = (_e42 * _e45);
    }
    float _e47 = k_1;
    return _e47;
}

float shadow_outside(Out v_2)
{
    float spread = v_2.mask.y;
    float4 box_1 = float4(((v_2.fade.xy - v_2.uv) + (spread).xx), (v_2.fade.zw - ((2.0 * spread)).xx));
    float4 radii = ((v_2.border > ZeroValuefloat4()) ? (v_2.border - (spread).xxxx) : (v_2.shape.x).xxxx);
    const float _e29 = rounded(box_1, radii, 0.0, v_2.point_);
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
    Out v_3 = (Out)0;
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
    float4 tex_1 = (float4)0;

    v_3 = input_1;
    float _e7 = v_3.options.z;
    if ((_e7 < 0.5)) {
        float4 _e12 = v_3.position;
        float _e16 = viewport.z;
        v_3.point_ = (_e12.xy / (_e16).xx);
    }
    float4 _e20 = v_3.color;
    color = _e20;
    float _e24 = v_3.options.z;
    if ((_e24 < 0.5)) {
        float _e31 = v_3.shape.w;
        if (!((_e31 > 0.5))) {
            float _e39 = v_3.shape.z;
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
        float4 _e47 = v_3.position;
        float4 _e50 = v_3.fade;
        const float2 _e51 = centred(_e47.xy, _e50);
        bool right = (_e51.x > 0.0);
        bool bottom = (_e51.y > 0.0);
        float _e60 = v_3.shape.x;
        corner = _e60;
        float _e64 = v_3.options.w;
        if ((_e64 > 0.5)) {
            float _e69 = v_3.border.x;
            float _e72 = v_3.border.y;
            float _e76 = v_3.border.w;
            float _e79 = v_3.border.z;
            corner = (bottom ? (right ? _e79 : _e76) : (right ? _e72 : _e69));
        }
        float _e82 = corner;
        float _e86 = v_3.fade.z;
        float _e89 = v_3.fade.w;
        float radius_1 = clamp(_e82, 0.0, (min(_e86, _e89) * 0.5));
        float4 _e96 = v_3.fade;
        float2 q_1 = (abs(_e51) - ((_e96.zw * 0.5) - (radius_1).xx));
        if (tiles) {
            float _e107 = v_3.shape.y;
            local_5 = (_e107 > 0.0);
        } else {
            local_5 = false;
        }
        bool _e111 = local_5;
        if (_e111) {
            float _e116 = v_3.shape.z;
            local_6 = (_e116 > 0.0);
        } else {
            local_6 = false;
        }
        bool _e120 = local_6;
        if (_e120) {
            float _e125 = v_3.shape.w;
            local_7 = (_e125 < 1.5);
        } else {
            local_7 = false;
        }
        bool _e129 = local_7;
        if (_e129) {
            float _e131 = color.w;
            Out _e132 = v_3;
            const float _e133 = shadow_outside(_e132);
            float _e141 = v_3.shape.y;
            float _e148 = v_3.shape.z;
            float _e156 = v_3.shape.z;
            float _e164 = v_3.shape.y;
            float4 _e168 = v_3.options;
            float4 _e176 = atlas.SampleLevel(tex_sampler, ((((float2(float(right), float(bottom)) * (_e141 + 1.0)) + (saturate(((((radius_1 + (4.0 * _e148))).xx - q_1) / ((radius_1 + (8.0 * _e156))).xx)) * _e164)) - _e168.xy) / float2(NagaDimensions2D(atlas))), 0.0);
            color.w = (_e131 * (_e133 * dot(_e176.wy, float2(0.99610895, 0.0038910506))));
        } else {
            float2 outside = max(q_1, ZeroValuefloat2());
            float reach = length(outside);
            float distance_ = ((reach + min(max(q_1.x, q_1.y), 0.0)) - radius_1);
            float2 gradient = ((reach > 0.0) ? (outside / (max(reach, 1e-20)).xx) : ((q_1.x > q_1.y) ? float2(1.0, 0.0) : float2(0.0, 1.0)));
            float _e213 = viewport.z;
            float2 slope = (gradient / (_e213).xx);
            float _e218 = v_3.shape.y;
            if ((_e218 < 0.0)) {
                float _e223 = v_3.shape.x;
                uint a_1 = naga_f2u32(_e223);
                float _e227 = v_3.shape.z;
                uint b_2 = naga_f2u32(_e227);
                float4 sides = (float4(float((a_1 & 4095u)), float((a_1 >> 12u)), float((b_2 & 4095u)), float((b_2 >> 12u))) / (16.0).xxxx);
                float across = (right ? sides.y : sides.w);
                float down = (bottom ? sides.z : sides.x);
                float4 _e252 = v_3.fade;
                float4 _e257 = v_3.fade;
                float4 box_2 = float4((_e252.xy + sides.wx), max(((_e257.zw - sides.wx) - sides.yz), ZeroValuefloat2()));
                float inner_radius = clamp((radius_1 - ((across + down) * 0.5)), 0.0, (min(box_2.z, box_2.w) * 0.5));
                float4 _e278 = v_3.position;
                const float2 _e280 = centred(_e278.xy, box_2);
                float2 iq = (abs(_e280) - ((box_2.zw * 0.5) - (inner_radius).xx));
                float inside = ((length(max(iq, ZeroValuefloat2())) + min(max(iq.x, iq.y), 0.0)) - inner_radius);
                float aa = (slope.x + slope.y);
                if ((box_2.z > 0.0)) {
                    local_8 = (box_2.w > 0.0);
                } else {
                    local_8 = false;
                }
                bool _e315 = local_8;
                float hollow = (_e315 ? saturate((0.5 - (inside / aa))) : 0.0);
                float _e318 = color.w;
                color.w = (_e318 * max((saturate((0.5 - (distance_ / aa))) - hollow), 0.0));
            } else {
                float _e329 = v_3.shape.z;
                if ((_e329 > 0.0)) {
                    float _e334 = v_3.shape.w;
                    if ((_e334 < 1.5)) {
                        float _e338 = color.w;
                        Out _e339 = v_3;
                        const float _e340 = shadow_outside(_e339);
                        color.w = (_e338 * _e340);
                    }
                    float _e344 = v_3.shape.z;
                    float x = (distance_ / (_e344 * 1.4142135));
                    float x2_ = (x * x);
                    float e = (sign(x) * sqrt((1.0 - exp(((-(x2_) * (1.2732395 + (0.147 * x2_))) / (1.0 + (0.147 * x2_)))))));
                    float _e367 = color.w;
                    color.w = (_e367 * (0.5 - (0.5 * e)));
                } else {
                    float dx = slope.x;
                    float dy = slope.y;
                    float _e384 = viewport.z;
                    float aa_1 = max(((radius_1 <= 0.0) ? max(dx, dy) : (dx + dy)), min(0.5, (1.0 / _e384)));
                    float outer = saturate((0.5 - (distance_ / aa_1)));
                    float _e395 = v_3.shape.y;
                    float inner = saturate((0.5 - ((distance_ + _e395) / aa_1)));
                    float _e402 = v_3.border.w;
                    float ba = (_e402 * (outer - inner));
                    float _e406 = color.w;
                    float fa = (_e406 * (outer - ba));
                    float alpha = (ba + fa);
                    float4 _e412 = v_3.border;
                    float4 _e415 = color;
                    float3 rgb_2 = ((alpha > 0.0) ? (((_e412.xyz * ba) + (_e415.xyz * fa)) / (max(alpha, 1e-5)).xxx) : ZeroValuefloat3());
                    color = float4(rgb_2, alpha);
                }
            }
        }
    }
    float _e435 = v_3.options.y;
    if ((_e435 > 0.5)) {
        tex_1 = given;
        if (!(has_texel)) {
            float2 _e443 = v_3.uv;
            float4 _e445 = atlas.SampleBias(tex_sampler, _e443, -0.5);
            tex_1 = _e445;
        }
        float _e448 = v_3.options.y;
        if ((_e448 > 1.5)) {
            premultiplied_1 = true;
            float4 _e452 = color;
            float4 _e454 = tex_1;
            float _e458 = color.w;
            rgb = ((_e452.xyz * _e454.xyz) * _e458);
            float _e462 = color.w;
            float _e464 = tex_1.w;
            color.w = (_e462 * _e464);
        } else {
            float4 _e466 = color;
            float4 _e468 = tex_1;
            float _e472 = color.w;
            float _e474 = tex_1.w;
            float _e477 = v_3.options.y;
            float4 _e478 = color;
            const float _e480 = firmness(_e477, _e478.xyz);
            const float _e481 = firm(_e474, _e480);
            color = float4((_e466.xyz * _e468.xyz), (_e472 * _e481));
        }
    }
    float _e486 = v_3.options.x;
    if ((_e486 > 0.0)) {
        float2 _e490 = v_3.point_;
        float4 _e492 = v_3.fade;
        float4 _e496 = v_3.fade;
        float4 _e499 = v_3.fade;
        float2 _e503 = v_3.point_;
        float2 distance_1 = min((_e490 - _e492.xy), ((_e496.xy + _e499.zw) - _e503));
        float _e511 = v_3.options.x;
        float f_1 = saturate((min(distance_1.x, distance_1.y) / _e511));
        float _e515 = color.w;
        color.w = (_e515 * f_1);
        float _e517 = scale;
        scale = (_e517 * f_1);
    }
    float _e521 = v_3.mask.x;
    if ((_e521 > 0.5)) {
        float _e526 = v_3.mask.x;
        float4 _e528 = v_3.position;
        const float _e530 = region(_e526, _e528.xy);
        float _e532 = color.w;
        color.w = (_e532 * _e530);
        float _e534 = scale;
        scale = (_e534 * _e530);
    }
    float _e538 = v_3.mask.x;
    float4 _e539 = color;
    float _e542 = color.w;
    float _e545 = color.w;
    float3 _e547 = rgb;
    float _e548 = scale;
    float _e551 = color.w;
    bool _e553 = premultiplied_1;
    const float4 _e555 = tinted(_e538, (_e553 ? float4((_e547 * _e548), _e551) : float4((_e539.xyz * _e542), _e545)));
    return _e555;
}

float4 shade(Out input_2)
{
    const float4 _e4 = shade_texel(input_2, ZeroValuefloat4(), false, true);
    return _e4;
}

uint2 glyph(uint i_1)
{
    switch(i_1) {
        case 1u: {
            return uint2(402653184u, 12u);
        }
        case 2u: {
            return uint2(1015808u, 0u);
        }
        case 3u: {
            return uint2(139432064u, 0u);
        }
        case 4u: {
            return uint2(340083712u, 17u);
        }
        case 5u: {
            return uint2(581052977u, 17u);
        }
        case 6u: {
            return uint2(35078671u, 30u);
        }
        case 7u: {
            return uint2(588727854u, 14u);
        }
        case 8u: {
            return uint2(597347886u, 14u);
        }
        case 9u: {
            return uint2(368409930u, 10u);
        }
        case 10u: {
            return uint2(561700398u, 15u);
        }
        default: {
            return (0u).xx;
        }
    }
}

float cell_hash(uint2 c)
{
    uint h = (uint)0;

    h = (((c.x * 1664525u) + (c.y * 1013904223u)) + 2654435769u);
    uint _e11 = h;
    uint _e12 = h;
    h = (_e11 ^ (_e12 >> 16u));
    uint _e16 = h;
    h = (_e16 * 2246822519u);
    uint _e19 = h;
    uint _e20 = h;
    h = (_e19 ^ (_e20 >> 13u));
    uint _e24 = h;
    h = (_e24 * 3266489917u);
    uint _e27 = h;
    uint _e28 = h;
    h = (_e27 ^ (_e28 >> 16u));
    uint _e32 = h;
    return (float((_e32 & 16777215u)) / 16777216.0);
}

int2 naga_f2i32(float2 value) {
    return int2(clamp(value, -2147483600.0, 2147483500.0));
}

uint2 naga_f2u32(float2 value) {
    return uint2(clamp(value, 0.0, 4294967000.0));
}

float4 characters(Out v_4)
{
    float shown = 1.0;
    float glyph_alpha = 1.0;
    bool scrambling = false;
    uint scramble = 0u;
    uint index_2 = (uint)0;
    float lit_ = 0.0;
    bool local_9 = (bool)0;

    float _e7 = viewport.z;
    float size = ((v_4.options.y - 2.0) * _e7);
    float3 reveal = v_4.color.xyz;
    float2 cell_size = (float2(6.0, 8.0) * size);
    float2 cell = floor((v_4.position.xy / cell_size));
    float2 to_centre = (((cell + (0.5).xx) * cell_size) - v_4.position.xy);
    float2 _e30 = ddx_fine(v_4.uv);
    float2 _e35 = ddy_fine(v_4.uv);
    float4 at_1 = atlas.SampleLevel(tex_sampler, ((v_4.uv + (_e30 * to_centre.x)) + (_e35 * to_centre.y)), 0.0);
    float4 own = atlas.Sample(tex_sampler, v_4.uv);
    uint2 c_2 = uint2(naga_f2i32(cell));
    if ((reveal.y > 0.0)) {
        float _e62 = viewport.z;
        float4 _e66 = viewport;
        float2 q_2 = (abs(((((v_4.position.xy / (_e62).xx) / _e66.xy) - (0.5).xx) - v_4.border.zw)) * 2.0);
        float2 q4_ = (((q_2 * q_2) * q_2) * q_2);
        shown = smoothstep((reveal.y * 0.35), (reveal.y * 1.35), (reveal.x - sqrt(sqrt((q4_.x + q4_.y)))));
        float _e101 = viewport.z;
        float4 _e105 = viewport;
        float2 qc = (abs(((((((cell + (0.5).xx) * cell_size) / (_e101).xx) / _e105.xy) - (0.5).xx) - v_4.border.zw)) * 2.0);
        float2 qc4_ = (((qc * qc) * qc) * qc);
        const float _e127 = cell_hash(c_2);
        float front = ((reveal.x - sqrt(sqrt((qc4_.x + qc4_.y)))) + ((_e127 - 0.5) * reveal.z));
        float into = (front / reveal.y);
        const float _e143 = cell_hash((c_2 + uint2(77u, 13u)));
        glyph_alpha = ((_e143 < pow(clamp(into, 0.0, 1.0), 0.7)) ? smoothstep(0.0, 0.6, into) : 0.0);
        scrambling = (into < 1.0);
        scramble = naga_f2u32((max(into, 0.0) * 12.0));
    }
    float3 straight = ((at_1.w > 0.0) ? (at_1.xyz / (at_1.w).xxx) : (0.0).xxx);
    index_2 = naga_f2u32((pow(clamp((((dot(straight, float3(0.299, 0.587, 0.114)) * at_1.w) - 0.3) / 0.65), 0.0, 1.0), 1.6) * 10.999));
    bool _e188 = scrambling;
    if (_e188) {
        uint _e190 = scramble;
        uint _e195 = scramble;
        const float _e198 = cell_hash((c_2 + uint2(((_e190 * 7u) + 1u), _e195)));
        index_2 = (1u + naga_f2u32((_e198 * 9.999)));
    }
    uint _e203 = index_2;
    const uint2 _e204 = glyph(_e203);
    uint2 fp = naga_f2u32(floor(((v_4.position.xy - (cell * cell_size)) / (size).xx)));
    if ((fp.x < 5u)) {
        local_9 = (fp.y < 7u);
    } else {
        local_9 = false;
    }
    bool _e224 = local_9;
    if (_e224) {
        lit_ = float(((((fp.y < 6u) ? (_e204.x >> (fp.y * 5u)) : _e204.y) >> (4u - fp.x)) & 1u));
    }
    float3 ink = (straight / (max(max(straight.x, max(straight.y, straight.z)), 0.25)).xxx);
    float _e251 = lit_;
    float _e252 = glyph_alpha;
    float _e256 = shown;
    float k_3 = ((_e251 * _e252) * lerp(1.0, 0.65, _e256));
    float _e265 = shown;
    float _e274 = shown;
    return float4((((ink * at_1.w) * k_3) + (((own.xyz * 0.88) * _e265) * (1.0 - k_3))), ((at_1.w * k_3) + ((own.w * _e274) * (1.0 - k_3))));
}

float4 dithered(Out v_5)
{
    float _e7 = viewport.z;
    float dot_ = ((v_5.options.y - 2.0) * _e7);
    if ((dot_ <= 0.5)) {
        float4 _e14 = atlas.Sample(tex_sampler, v_5.uv);
        return _e14;
    }
    float2 cell_1 = floor((v_5.position.xy / (dot_).xx));
    float2 centre = (((cell_1 + (0.5).xx) * dot_) - v_5.position.xy);
    float2 _e31 = ddx_fine(v_5.uv);
    float2 _e36 = ddy_fine(v_5.uv);
    float4 tex_2 = atlas.SampleLevel(tex_sampler, ((v_5.uv + (_e31 * centre.x)) + (_e36 * centre.y)), 0.0);
    if ((tex_2.w <= 0.0)) {
        return tex_2;
    }
    uint2 c_3 = (uint2(naga_f2i32(cell_1)) & (3u).xx);
    uint a_2 = (c_3.x ^ c_3.y);
    uint b_3 = c_3.y;
    float bayer = float((((((a_2 & 1u) << 3u) | ((b_3 & 1u) << 2u)) | (a_2 & 2u)) | ((b_3 & 2u) >> 1u)));
    float3 straight_1 = (tex_2.xyz / (tex_2.w).xxx);
    float peak = max(straight_1.x, max(straight_1.y, straight_1.z));
    return float4((((peak > ((bayer + 0.5) / 16.0)) ? (straight_1 / (max(peak, 1e-5)).xxx) : (straight_1 * 0.08)) * tex_2.w), tex_2.w);
}

float4 supersampled(Out v_6)
{
    float2 dx_1 = ddx_fine(v_6.uv);
    float2 dy_1 = ddy_fine(v_6.uv);
    float2 x_1 = float2((length(float2(dx_1.x, dy_1.x)) * 0.25), 0.0);
    float2 y = float2(0.0, (length(float2(dx_1.y, dy_1.y)) * 0.25));
    float4 _e27 = atlas.SampleLevel(tex_sampler, ((v_6.uv - x_1) - y), 0.0);
    float4 _e34 = atlas.SampleLevel(tex_sampler, ((v_6.uv + x_1) - y), 0.0);
    float4 _e42 = atlas.SampleLevel(tex_sampler, ((v_6.uv - x_1) + y), 0.0);
    float4 _e50 = atlas.SampleLevel(tex_sampler, ((v_6.uv + x_1) + y), 0.0);
    float4 s = (((_e27 + _e34) + _e42) + _e50);
    return (s * 0.25);
}

float4 perspective_edges(Out v_7)
{
    float2 p_4 = v_7.point_;
    float2 q_3 = v_7.border.zw;
    float w_1 = max(((dot(q_3, p_4) + 1.0) - v_7.options.w), 0.0001);
    float2 d_1 = (float2((dot(v_7.shape.xy, p_4) + v_7.border.x), (dot(v_7.shape.zw, p_4) + v_7.border.y)) / (w_1).xx);
    float _e56 = viewport.z;
    float2x2 j = mul((_e56 / w_1), float2x2(float2((v_7.shape.x - (d_1.x * q_3.x)), (v_7.shape.z - (d_1.y * q_3.x))), float2((v_7.shape.y - (d_1.x * q_3.y)), (v_7.shape.w - (d_1.y * q_3.y)))));
    float det = abs(determinant(j));
    float across_1 = (det / max(length(j[1]), 1e-20));
    float down_1 = (det / max(length(j[0]), 1e-20));
    float2 lo = (p_4 - v_7.fade.xy);
    float2 hi = ((v_7.fade.xy + v_7.fade.zw) - p_4);
    float c_4 = saturate((min((min(lo.x, hi.x) * across_1), (min(lo.y, hi.y) * down_1)) + 0.5));
    float _e94 = ddx_fine(v_7.uv.x);
    float _e97 = ddy_fine(v_7.uv.x);
    float _e101 = ddx_fine(p_4.x);
    float _e103 = ddy_fine(p_4.x);
    float _e111 = ddx_fine(v_7.uv.y);
    float _e114 = ddy_fine(v_7.uv.y);
    float _e118 = ddx_fine(p_4.y);
    float _e120 = ddy_fine(p_4.y);
    float2 k_4 = float2((length(float2(_e94, _e97)) / max(length(float2(_e101, _e103)), 1e-20)), (length(float2(_e111, _e114)) / max(length(float2(_e118, _e120)), 1e-20)));
    float2 half_1 = ((0.5).xx / float2(NagaDimensions2D(atlas)));
    float2 uv_2 = clamp(v_7.uv, ((v_7.uv - (lo * k_4)) + half_1), ((v_7.uv + (hi * k_4)) - half_1));
    float4 _e146 = atlas.SampleLevel(tex_sampler, uv_2, 0.0);
    return (_e146 * c_4);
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
        float s_1 = viewport.z;
        float2 _e32 = p;
        float2 _e33 = p;
        float2 _e41 = p;
        float2 _e49 = p;
        float2 _e57 = p;
        float2 out_ = ((_e57 == v.fade.xy) ? (floor(((_e49 * s_1) + (0.001).xx)) / (s_1).xx) : ((_e41 == (v.fade.xy + v.fade.zw)) ? (ceil(((_e33 * s_1) - (0.001).xx)) / (s_1).xx) : _e32));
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
        w = max(((dot(v.border.zw, _e100) + 1.0) - v.options.w), 0.0001);
    }
    float _e110 = position.x;
    float _e113 = viewport.x;
    float _e117 = w;
    float _e119 = w;
    float _e121 = position.y;
    float _e124 = viewport.y;
    float _e130 = w;
    float2 _e134 = along;
    float2 _e140 = p;
    const Out out_1 = ConstructOut(float4((((_e110 / _e113) * 2.0) - _e117), (_e119 - ((_e121 / _e124) * 2.0)), 0.0, _e130), (v.uv.xy + (_e134 * v.uv.zw)), v.color, _e140, v.fade, v.options, v.shape, v.border, v.mask);
    const VertexOutput_vs out_1_ = { out_1.uv, out_1.color, out_1.point_, out_1.fade, out_1.options, out_1.shape, out_1.border, out_1.mask, out_1.position };
    return out_1_;
}

float4 zgx_image_effect(FragmentInput_zgx_image_effect fragmentinput_zgx_image_effect) : SV_Target0
{
    Out input = { fragmentinput_zgx_image_effect.position_3, fragmentinput_zgx_image_effect.uv_1, fragmentinput_zgx_image_effect.color_2, fragmentinput_zgx_image_effect.point_1, fragmentinput_zgx_image_effect.fade_1, fragmentinput_zgx_image_effect.options_1, fragmentinput_zgx_image_effect.shape_1, fragmentinput_zgx_image_effect.border_1, fragmentinput_zgx_image_effect.mask_1 };
    Out v_1 = (Out)0;
    float4 tex = (float4)0;

    if ((input.options.y <= 2.0)) {
        const float4 _e5 = shade(input);
        return _e5;
    }
    if ((input.options.z > 1.5)) {
        const float4 _e10 = perspective_edges(input);
        const float4 _e13 = shade_texel(input, _e10, true, true);
        return _e13;
    }
    v_1 = input;
    float _e18 = v_1.options.w;
    if ((_e18 < -1.5)) {
        Out _e21 = v_1;
        const float4 _e22 = supersampled(_e21);
        tex = _e22;
    } else {
        float _e25 = v_1.options.w;
        if ((_e25 < -0.5)) {
            Out _e28 = v_1;
            const float4 _e29 = characters(_e28);
            tex = _e29;
            float _e36 = v_1.color.w;
            v_1.color = float4(1.0, 1.0, 1.0, _e36);
        } else {
            Out _e38 = v_1;
            const float4 _e39 = dithered(_e38);
            tex = _e39;
        }
    }
    Out _e40 = v_1;
    float4 _e41 = tex;
    const float4 _e44 = shade_texel(_e40, _e41, true, true);
    return _e44;
}
