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
    float4 retained : SV_Target0;
    float4 drawable : SV_Target1;
};

cbuffer viewport : register(b0) { float4 viewport; }
Texture2D<float4> atlas : register(t0);
ByteAddressBuffer regions : register(t1);
SamplerState tex_sampler : register(s0);
ByteAddressBuffer points : register(t2);

struct VertexOutput_vs {
    float2 uv : LOC0;
    nointerpolation float4 color_3 : LOC1;
    float2 point_ : LOC2;
    nointerpolation float4 fade : LOC3;
    nointerpolation float4 options : LOC4;
    nointerpolation float4 shape : LOC5;
    nointerpolation float4 border : LOC6;
    nointerpolation float4 mask : LOC7;
    float4 position_2 : SV_Position;
};

struct FragmentInput_fs_polyline {
    float2 uv_1 : LOC0;
    nointerpolation float4 color_4 : LOC1;
    float2 point_1 : LOC2;
    nointerpolation float4 fade_1 : LOC3;
    nointerpolation float4 options_1 : LOC4;
    nointerpolation float4 shape_1 : LOC5;
    nointerpolation float4 border_1 : LOC6;
    nointerpolation float4 mask_1 : LOC7;
    float4 position_3 : SV_Position;
};

struct FragmentInput_fs_polyline_both {
    float2 uv_2 : LOC0;
    nointerpolation float4 color_5 : LOC1;
    float2 point_2 : LOC2;
    nointerpolation float4 fade_2 : LOC3;
    nointerpolation float4 options_2 : LOC4;
    nointerpolation float4 shape_2 : LOC5;
    nointerpolation float4 border_2 : LOC6;
    nointerpolation float4 mask_2 : LOC7;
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
    float2 d_4 = ((abs(q) - half_) + (radius).xx);
    float sdf = ((length(max(d_4, ZeroValuefloat2())) + min(max(d_4.x, d_4.y), 0.0)) - radius);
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
    float4 c = float4((premultiplied.xyz / (premultiplied.w).xxx), 1.0);
    float3 rgb_1 = saturate(float3(dot(g.color0_, c), dot(g.color1_, c), dot(g.color2_, c)));
    return float4((rgb_1 * premultiplied.w), premultiplied.w);
}

float4 ZeroValuefloat4() {
    return (float4)0;
}

float faded(float4 b_1, float4 f, float2 p_2)
{
    float4 t_1 = saturate((float4((p_2.y - b_1.y), (b_1.z - p_2.x), (b_1.w - p_2.y), (p_2.x - b_1.x)) / f));
    float4 k_6 = ((f > ZeroValuefloat4()) ? ((t_1 * t_1) * ((3.0).xxxx - (2.0 * t_1))) : (1.0).xxxx);
    return (((k_6.x * k_6.y) * k_6.z) * k_6.w);
}

float region(float index_1, float2 position_1)
{
    float k_1 = (float)0;

    Region g_1 = ConstructRegion(asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+0)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+16)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+32)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+48)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+64)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+80)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+96)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+112)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+128)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+144)));
    float _e10 = viewport.z;
    float2 p_9 = (position_1 / (_e10).xx);
    const float _e17 = rounded(g_1.round0_, g_1.radii0_, g_1.tint.y, p_9);
    const float _e22 = rounded(g_1.round1_, g_1.radii1_, g_1.tint.z, p_9);
    k_1 = (_e17 * _e22);
    float _e25 = k_1;
    const float _e28 = faded(g_1.fade_box, g_1.fade, p_9);
    k_1 = (_e25 * _e28);
    if ((g_1.tint.w > 0.5)) {
        Region o = ConstructRegion(asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+0)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+16)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+32)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+48)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+64)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+80)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+96)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+112)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+128)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+144)));
        float _e42 = k_1;
        const float _e45 = faded(o.fade_box, o.fade, p_9);
        k_1 = (_e42 * _e45);
    }
    float _e47 = k_1;
    return _e47;
}

float shadow_outside(Out v_3)
{
    float spread = v_3.mask.y;
    float4 box_2 = float4(((v_3.fade.xy - v_3.uv) + (spread).xx), (v_3.fade.zw - ((2.0 * spread)).xx));
    float4 radii = ((v_3.border > ZeroValuefloat4()) ? (v_3.border - (spread).xxxx) : (v_3.shape.x).xxxx);
    const float _e29 = rounded(box_2, radii, 0.0, v_3.point_);
    return (1.0 - _e29);
}

float edge_blur(float d, float sigma)
{
    float x_2 = (d / (sigma * 1.4142135));
    float x2_ = (x_2 * x_2);
    float e_1 = (sign(x_2) * sqrt((1.0 - exp(((-(x2_) * (1.2732395 + (0.147 * x2_))) / (1.0 + (0.147 * x2_)))))));
    return (0.5 - (0.5 * e_1));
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

float4 shade_texel(Out input, float4 given, bool has_texel, bool tiles)
{
    Out v_4 = (Out)0;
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

    v_4 = input;
    float _e7 = v_4.options.z;
    if ((_e7 < 0.5)) {
        float4 _e12 = v_4.position;
        float _e16 = viewport.z;
        v_4.point_ = (_e12.xy / (_e16).xx);
    }
    float4 _e20 = v_4.color;
    color = _e20;
    float _e24 = v_4.options.z;
    if ((_e24 < 0.5)) {
        float _e31 = v_4.shape.w;
        if (!((_e31 > 0.5))) {
            float _e39 = v_4.shape.z;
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
        float4 _e47 = v_4.position;
        float4 _e50 = v_4.fade;
        const float2 _e51 = centred(_e47.xy, _e50);
        bool right = (_e51.x > 0.0);
        bool bottom = (_e51.y > 0.0);
        float _e60 = v_4.shape.x;
        corner = _e60;
        float _e64 = v_4.options.w;
        if ((_e64 > 0.5)) {
            float _e69 = v_4.border.x;
            float _e72 = v_4.border.y;
            float _e76 = v_4.border.w;
            float _e79 = v_4.border.z;
            corner = (bottom ? (right ? _e79 : _e76) : (right ? _e72 : _e69));
        }
        float _e82 = corner;
        float _e86 = v_4.fade.z;
        float _e89 = v_4.fade.w;
        float radius_1 = clamp(_e82, 0.0, (min(_e86, _e89) * 0.5));
        float4 _e96 = v_4.fade;
        float2 q_1 = (abs(_e51) - ((_e96.zw * 0.5) - (radius_1).xx));
        if (tiles) {
            float _e107 = v_4.shape.y;
            local_5 = (_e107 > 0.0);
        } else {
            local_5 = false;
        }
        bool _e111 = local_5;
        if (_e111) {
            float _e116 = v_4.shape.z;
            local_6 = (_e116 > 0.0);
        } else {
            local_6 = false;
        }
        bool _e120 = local_6;
        if (_e120) {
            float _e125 = v_4.shape.w;
            local_7 = (_e125 < 1.5);
        } else {
            local_7 = false;
        }
        bool _e129 = local_7;
        if (_e129) {
            float _e137 = v_4.shape.y;
            float _e144 = v_4.shape.z;
            float _e152 = v_4.shape.z;
            float _e160 = v_4.shape.y;
            float4 _e164 = v_4.options;
            float4 _e172 = atlas.SampleLevel(tex_sampler, ((((float2(float(right), float(bottom)) * (_e137 + 1.0)) + (saturate(((((radius_1 + (4.0 * _e144))).xx - q_1) / ((radius_1 + (8.0 * _e152))).xx)) * _e160)) - _e164.xy) / float2(NagaDimensions2D(atlas))), 0.0);
            float held = dot(_e172.wy, float2(0.99610895, 0.0038910506));
            float d_5 = ((length(max(q_1, ZeroValuefloat2())) + min(max(q_1.x, q_1.y), 0.0)) - radius_1);
            float _e189 = color.w;
            Out _e190 = v_4;
            const float _e191 = shadow_outside(_e190);
            float _e194 = v_4.shape.z;
            const float _e195 = edge_blur(d_5, _e194);
            float _e201 = v_4.options.w;
            color.w = (_e189 * (_e191 * saturate((held + ((_e201 > 1.5) ? 0.0 : (_e195 - 0.5))))));
        } else {
            float2 outside = max(q_1, ZeroValuefloat2());
            float reach = length(outside);
            float distance_ = ((reach + min(max(q_1.x, q_1.y), 0.0)) - radius_1);
            float2 gradient = ((reach > 0.0) ? (outside / (max(reach, 1e-20)).xx) : ((q_1.x > q_1.y) ? float2(1.0, 0.0) : float2(0.0, 1.0)));
            float _e238 = viewport.z;
            float2 slope = (gradient / (_e238).xx);
            float _e243 = v_4.shape.y;
            if ((_e243 < 0.0)) {
                float _e248 = v_4.shape.x;
                uint a_2 = naga_f2u32(_e248);
                float _e252 = v_4.shape.z;
                uint b_3 = naga_f2u32(_e252);
                float4 sides = (float4(float((a_2 & 4095u)), float((a_2 >> 12u)), float((b_3 & 4095u)), float((b_3 >> 12u))) / (16.0).xxxx);
                float across = (right ? sides.y : sides.w);
                float down = (bottom ? sides.z : sides.x);
                float4 _e277 = v_4.fade;
                float4 _e282 = v_4.fade;
                float4 box_3 = float4((_e277.xy + sides.wx), max(((_e282.zw - sides.wx) - sides.yz), ZeroValuefloat2()));
                float inner_radius = clamp((radius_1 - ((across + down) * 0.5)), 0.0, (min(box_3.z, box_3.w) * 0.5));
                float4 _e303 = v_4.position;
                const float2 _e305 = centred(_e303.xy, box_3);
                float2 iq = (abs(_e305) - ((box_3.zw * 0.5) - (inner_radius).xx));
                float inside = ((length(max(iq, ZeroValuefloat2())) + min(max(iq.x, iq.y), 0.0)) - inner_radius);
                float aa = length(slope);
                if ((box_3.z > 0.0)) {
                    local_8 = (box_3.w > 0.0);
                } else {
                    local_8 = false;
                }
                bool _e338 = local_8;
                float hollow = (_e338 ? saturate((0.5 - (inside / aa))) : 0.0);
                float _e341 = color.w;
                color.w = (_e341 * max((saturate((0.5 - (distance_ / aa))) - hollow), 0.0));
            } else {
                float _e352 = v_4.shape.z;
                if ((_e352 > 0.0)) {
                    float _e357 = v_4.shape.w;
                    if ((_e357 < 1.5)) {
                        float _e361 = color.w;
                        Out _e362 = v_4;
                        const float _e363 = shadow_outside(_e362);
                        color.w = (_e361 * _e363);
                    }
                    float _e366 = color.w;
                    float _e369 = v_4.shape.z;
                    const float _e370 = edge_blur(distance_, _e369);
                    color.w = (_e366 * _e370);
                } else {
                    float dx = slope.x;
                    float dy = slope.y;
                    float _e383 = viewport.z;
                    float aa_1 = max(((radius_1 <= 0.0) ? max(dx, dy) : length(slope)), min(0.5, (1.0 / _e383)));
                    float outer = saturate((0.5 - (distance_ / aa_1)));
                    float _e394 = v_4.shape.y;
                    float inner = saturate((0.5 - ((distance_ + _e394) / aa_1)));
                    float _e401 = v_4.border.w;
                    float ba = (_e401 * (outer - inner));
                    float _e405 = color.w;
                    float fa = (_e405 * (outer - ba));
                    float alpha = (ba + fa);
                    float4 _e411 = v_4.border;
                    float4 _e414 = color;
                    float3 rgb_2 = ((alpha > 0.0) ? (((_e411.xyz * ba) + (_e414.xyz * fa)) / (max(alpha, 1e-5)).xxx) : ZeroValuefloat3());
                    color = float4(rgb_2, alpha);
                }
            }
        }
    }
    float _e434 = v_4.options.y;
    if ((_e434 > 0.5)) {
        tex = given;
        if (!(has_texel)) {
            float2 _e442 = v_4.uv;
            float4 _e444 = atlas.SampleBias(tex_sampler, _e442, -0.5);
            tex = _e444;
        }
        float _e447 = v_4.options.y;
        if ((_e447 > 1.5)) {
            premultiplied_1 = true;
            float4 _e451 = color;
            float4 _e453 = tex;
            float _e457 = color.w;
            rgb = ((_e451.xyz * _e453.xyz) * _e457);
            float _e461 = color.w;
            float _e463 = tex.w;
            color.w = (_e461 * _e463);
        } else {
            float4 _e465 = color;
            float4 _e467 = tex;
            float _e471 = color.w;
            float _e473 = tex.w;
            float _e476 = v_4.options.y;
            float4 _e477 = color;
            const float _e479 = firmness(_e476, _e477.xyz);
            const float _e480 = firm(_e473, _e479);
            color = float4((_e465.xyz * _e467.xyz), (_e471 * _e480));
        }
    }
    float _e485 = v_4.options.x;
    if ((_e485 > 0.0)) {
        float2 _e489 = v_4.point_;
        float4 _e491 = v_4.fade;
        float4 _e495 = v_4.fade;
        float4 _e498 = v_4.fade;
        float2 _e502 = v_4.point_;
        float2 distance_1 = min((_e489 - _e491.xy), ((_e495.xy + _e498.zw) - _e502));
        float _e510 = v_4.options.x;
        float f_1 = saturate((min(distance_1.x, distance_1.y) / _e510));
        float _e514 = color.w;
        color.w = (_e514 * f_1);
        float _e516 = scale;
        scale = (_e516 * f_1);
    }
    float _e520 = v_4.mask.x;
    if ((_e520 > 0.5)) {
        float _e525 = v_4.mask.x;
        float4 _e527 = v_4.position;
        const float _e529 = region(_e525, _e527.xy);
        float _e531 = color.w;
        color.w = (_e531 * _e529);
        float _e533 = scale;
        scale = (_e533 * _e529);
    }
    float _e537 = v_4.mask.x;
    float4 _e538 = color;
    float _e541 = color.w;
    float _e544 = color.w;
    float3 _e546 = rgb;
    float _e547 = scale;
    float _e550 = color.w;
    bool _e552 = premultiplied_1;
    const float4 _e554 = tinted(_e537, (_e552 ? float4((_e546 * _e547), _e550) : float4((_e538.xyz * _e541), _e544)));
    return _e554;
}

float4 shade(Out input_1)
{
    const float4 _e4 = shade_texel(input_1, ZeroValuefloat4(), false, true);
    return _e4;
}

float zgx_distance(float2 p_3, float2 a_1, float2 b_2)
{
    float2 pa = (p_3 - a_1);
    float2 ba_1 = (b_2 - a_1);
    return length((pa - (ba_1 * clamp((dot(pa, ba_1) / max(dot(ba_1, ba_1), 1e-12)), 0.0, 1.0))));
}

float zgx_join(float d_1, float2 p_4, float2 v_5, float2 d0_, float2 d1_, float h, float join, float limit)
{
    bool local_9 = (bool)0;
    bool local_10 = (bool)0;
    bool local_11 = (bool)0;
    bool local_12 = (bool)0;

    float turn = ((d0_.x * d1_.y) - (d0_.y * d1_.x));
    if (!((join > 1.5))) {
        local_9 = (abs(turn) < 1e-6);
    } else {
        local_9 = true;
    }
    bool _e24 = local_9;
    if (_e24) {
        return d_1;
    }
    float side = ((turn > 0.0) ? -1.0 : 1.0);
    float2 n0_ = (float2(-(d0_.y), d0_.x) * side);
    float2 n1_ = (float2(-(d1_.y), d1_.x) * side);
    float2 m = normalize((n0_ + n1_));
    float cos_half = sqrt(max(((1.0 + dot(n0_, n1_)) * 0.5), 0.0));
    float2 q_2 = (p_4 - v_5);
    if ((join < 0.5)) {
        local_10 = (cos_half > 1e-6);
    } else {
        local_10 = false;
    }
    bool _e58 = local_10;
    if (_e58) {
        local_11 = ((1.0 / cos_half) <= limit);
    } else {
        local_11 = false;
    }
    bool _e65 = local_11;
    if (_e65) {
        float2 a_3 = (v_5 + (n0_ * h));
        float2 b_4 = (v_5 + (n1_ * h));
        float2 tip = (v_5 + (m * (h / cos_half)));
        float inside_1 = max(max((dot(q_2, n0_) - h), (dot(q_2, n1_) - h)), max(-(dot(q_2, d0_)), dot(q_2, d1_)));
        const float _e83 = zgx_distance(p_4, a_3, tip);
        const float _e84 = zgx_distance(p_4, tip, b_4);
        float kite = ((inside_1 <= 0.0) ? inside_1 : min(_e83, _e84));
        return min(d_1, kite);
    }
    if (!((dot(q_2, d0_) < 0.0))) {
        local_12 = (dot(q_2, d1_) > 0.0);
    } else {
        local_12 = true;
    }
    bool _e100 = local_12;
    if (_e100) {
        return d_1;
    }
    return max(d_1, min((dot(q_2, m) - (h * cos_half)), ((h + 1.0) - length(q_2))));
}

float zgx_cap(float d_2, float2 p_5, float2 e, float2 out_, float h_1, float cap)
{
    float2 q_3 = (p_5 - e);
    float along_1 = dot(q_3, out_);
    if ((cap < 0.5)) {
        return max(d_2, min(along_1, ((h_1 + 1.0) - length(q_3))));
    }
    if ((cap > 1.5)) {
        return d_2;
    }
    float2 box_4 = (abs(float2((along_1 - (h_1 * 0.5)), dot(q_3, float2(-(out_.y), out_.x)))) - float2((h_1 * 0.5), h_1));
    return min(d_2, (length(max(box_4, (0.0).xx)) + min(max(box_4.x, box_4.y), 0.0)));
}

uint naga_div(uint lhs, uint rhs) {
    return lhs / (rhs == 0u ? 1u : rhs);
}

uint zgx_seek(uint first, uint count, float x)
{
    uint lo = 0u;
    uint hi = (uint)0;

    hi = count;
    uint2 loop_bound = uint2(4294967295u, 4294967295u);
    while(true) {
        if (all(loop_bound == uint2(0u, 0u))) { break; }
        loop_bound -= uint2(loop_bound.y == 0u, 1u);
        uint _e6 = lo;
        uint _e7 = hi;
        if ((_e6 >= _e7)) {
            break;
        }
        uint _e9 = lo;
        uint _e10 = hi;
        uint mid = naga_div((_e9 + _e10), 2u);
        float _e18 = asfloat(points.Load(0+(first + mid)*8));
        if ((_e18 < x)) {
            lo = (mid + 1u);
        } else {
            hi = mid;
        }
    }
    uint _e22 = lo;
    return _e22;
}

float zgx_round_box(float2 p_6, float4 box_1, float4 corners)
{
    float2 q0_ = (p_6 - (box_1.xy + (box_1.zw * 0.5)));
    float r_1 = ((q0_.y < 0.0) ? ((q0_.x > 0.0) ? corners.y : corners.x) : ((q0_.x > 0.0) ? corners.z : corners.w));
    float2 q_4 = ((abs(q0_) - (box_1.zw * 0.5)) + (r_1).xx);
    return ((length(max(q_4, (0.0).xx)) + min(max(q_4.x, q_4.y), 0.0)) - r_1);
}

float zgx_erf(float x_1)
{
    float x2_1 = (x_1 * x_1);
    return (sign(x_1) * sqrt((1.0 - exp(((-(x2_1) * (1.2732395 + (0.147 * x2_1))) / (1.0 + (0.147 * x2_1)))))));
}

float zgx_span(float p_7, float lo_1, float hi_1, float k_2)
{
    const float _e7 = zgx_erf(((hi_1 - p_7) * k_2));
    const float _e10 = zgx_erf(((lo_1 - p_7) * k_2));
    return (0.5 * (_e7 - _e10));
}

float zgx_band(float2 p_8, float4 hole, bool top, float2 corners_1, float k_3)
{
    float covered = 0.0;
    uint i_1 = 0u;

    float radius_2 = max(corners_1.x, corners_1.y);
    if ((radius_2 <= 0.0)) {
        return 0.0;
    }
    float edge = (top ? hole.y : (hole.y + hole.w));
    float reach_1 = (2.1213202 / k_3);
    float near = clamp((top ? ((p_8.y - reach_1) - edge) : ((edge - p_8.y) - reach_1)), 0.0, radius_2);
    float far = clamp((top ? ((p_8.y + reach_1) - edge) : ((edge - p_8.y) + reach_1)), 0.0, radius_2);
    if ((far <= near)) {
        return 0.0;
    }
    float first_1 = acos((1.0 - (near / radius_2)));
    float step_ = ((acos((1.0 - (far / radius_2))) - first_1) / 8.0);
    uint2 loop_bound_1 = uint2(4294967295u, 4294967295u);
    bool loop_init = true;
    while(true) {
        if (all(loop_bound_1 == uint2(0u, 0u))) { break; }
        loop_bound_1 -= uint2(loop_bound_1.y == 0u, 1u);
        if (!loop_init) {
            uint _e104 = i_1;
            i_1 = (_e104 + 1u);
        }
        loop_init = false;
        uint _e53 = i_1;
        if ((_e53 < 8u)) {
        } else {
            break;
        }
        {
            uint _e56 = i_1;
            float angle = (first_1 + ((float(_e56) + 0.5) * step_));
            float in_from_edge = (radius_2 * (1.0 - cos(angle)));
            float2 into = max((corners_1 - (in_from_edge).xx), (0.0).xx);
            float2 cut = (corners_1 - sqrt(max(((corners_1 * corners_1) - (into * into)), (0.0).xx)));
            float t_2 = (((top ? (edge + in_from_edge) : (edge - in_from_edge)) - p_8.y) * k_3);
            float _e85 = covered;
            const float _e100 = zgx_span(p_8.x, (hole.x + cut.x), ((hole.x + hole.z) - cut.y), k_3);
            covered = (_e85 + ((exp((-(t_2) * t_2)) * sin(angle)) * _e100));
        }
    }
    float _e106 = covered;
    return ((((_e106 * radius_2) * step_) * k_3) * 0.56418955);
}

float4 zgx_inset(Out v_6)
{
    float covered_1 = (float)0;
    float4 color_1 = (float4)0;

    float _e5 = viewport.z;
    float2 p_10 = (v_6.position.xy / (_e5).xx);
    uint first_2 = (naga_f2u32(v_6.mask.y) - 1u);
    float2 offset = asfloat(points.Load2(first_2*8));
    float sigma_1 = asfloat(points.Load(0+(first_2 + 1u)*8));
    float spread_1 = asfloat(points.Load(4+(first_2 + 1u)*8));
    float4 hole_1 = float4(((v_6.fade.xy + offset) + (spread_1).xx), max((v_6.fade.zw - ((spread_1 * 2.0)).xx), (0.0).xx));
    float4 r_2 = min(max((v_6.border - (spread_1).xxxx), (0.0).xxxx), ((min(hole_1.z, hole_1.w) * 0.5)).xxxx);
    float k_7 = (1.0 / (max(sigma_1, 0.0001) * 1.4142135));
    float a_4 = (hole_1.y + max(r_2.x, r_2.y));
    float b_5 = ((hole_1.y + hole_1.w) - max(r_2.z, r_2.w));
    const float _e80 = zgx_span(p_10.x, hole_1.x, (hole_1.x + hole_1.z), k_7);
    const float _e82 = zgx_span(p_10.y, a_4, b_5, k_7);
    covered_1 = ((b_5 > a_4) ? (_e80 * _e82) : 0.0);
    float _e87 = covered_1;
    const float _e90 = zgx_band(p_10, hole_1, true, r_2.xy, k_7);
    covered_1 = (_e87 + _e90);
    float _e92 = covered_1;
    const float _e95 = zgx_band(p_10, hole_1, false, r_2.wz, k_7);
    covered_1 = (_e92 + _e95);
    float _e100 = viewport.z;
    float aa_2 = max((1.0 / _e100), 0.5);
    const float _e107 = zgx_round_box(p_10, v_6.fade, v_6.border);
    float cover = clamp((0.5 - (_e107 / aa_2)), 0.0, 1.0);
    float _e122 = covered_1;
    color_1 = ((float4((v_6.color.xyz * v_6.color.w), v_6.color.w) * clamp((1.0 - _e122), 0.0, 1.0)) * cover);
    if ((v_6.mask.x > 0.5)) {
        float4 _e134 = color_1;
        const float _e139 = region(v_6.mask.x, v_6.position.xy);
        color_1 = (_e134 * _e139);
    }
    float4 _e143 = color_1;
    const float4 _e144 = tinted(v_6.mask.x, _e143);
    return _e144;
}

float4 zgx_polyline(Out input_2)
{
    float d_3 = 1000000000.0;
    uint k_4 = (uint)0;
    uint k_5 = (uint)0;
    float4 color_2 = (float4)0;

    if ((input_2.shape.x > 1.5)) {
        const float4 _e5 = zgx_inset(input_2);
        return _e5;
    }
    float _e10 = viewport.z;
    float2 p_11 = (input_2.position.xy / (_e10).xx);
    uint first_3 = (naga_f2u32(input_2.mask.y) - 1u);
    uint count_1 = naga_f2u32(input_2.mask.z);
    float h_2 = input_2.border.x;
    float cap_1 = input_2.border.y;
    float join_1 = input_2.border.z;
    float limit_1 = input_2.border.w;
    float reach_2 = ((h_2 * max(limit_1, 1.42)) + 1.0);
    const uint _e36 = zgx_seek(first_3, count_1, (p_11.x - reach_2));
    uint lo_2 = ((_e36 == 0u) ? 0u : (_e36 - 1u));
    const uint _e47 = zgx_seek(first_3, count_1, ((p_11.x + reach_2) + 0.001));
    uint hi_2 = min(min(_e47, (count_1 - 1u)), (lo_2 + 32u));
    k_4 = lo_2;
    uint2 loop_bound_2 = uint2(4294967295u, 4294967295u);
    bool loop_init_1 = true;
    while(true) {
        if (all(loop_bound_2 == uint2(0u, 0u))) { break; }
        loop_bound_2 -= uint2(loop_bound_2.y == 0u, 1u);
        if (!loop_init_1) {
            uint _e75 = k_4;
            k_4 = (_e75 + 1u);
        }
        loop_init_1 = false;
        uint _e57 = k_4;
        if ((_e57 < hi_2)) {
        } else {
            break;
        }
        {
            float _e59 = d_3;
            uint _e61 = k_4;
            float2 _e64 = asfloat(points.Load2((first_3 + _e61)*8));
            uint _e66 = k_4;
            float2 _e71 = asfloat(points.Load2(((first_3 + _e66) + 1u)*8));
            const float _e72 = zgx_distance(p_11, _e64, _e71);
            d_3 = min(_e59, _e72);
        }
    }
    float _e77 = d_3;
    d_3 = (_e77 - h_2);
    if ((join_1 < 1.5)) {
        k_5 = max(lo_2, 1u);
        uint2 loop_bound_3 = uint2(4294967295u, 4294967295u);
        bool loop_init_2 = true;
        while(true) {
            if (all(loop_bound_3 == uint2(0u, 0u))) { break; }
            loop_bound_3 -= uint2(loop_bound_3.y == 0u, 1u);
            if (!loop_init_2) {
                uint _e112 = k_5;
                k_5 = (_e112 + 1u);
            }
            loop_init_2 = false;
            uint _e84 = k_5;
            if ((_e84 < hi_2)) {
            } else {
                break;
            }
            {
                uint _e87 = k_5;
                float2 a_5 = asfloat(points.Load2(((first_3 + _e87) - 1u)*8));
                uint _e94 = k_5;
                float2 b_6 = asfloat(points.Load2((first_3 + _e94)*8));
                uint _e99 = k_5;
                float2 c_1 = asfloat(points.Load2(((first_3 + _e99) + 1u)*8));
                float _e105 = d_3;
                const float _e110 = zgx_join(_e105, p_11, b_6, normalize((b_6 - a_5)), normalize((c_1 - b_6)), h_2, join_1, limit_1);
                d_3 = _e110;
            }
        }
    }
    if ((cap_1 < 1.5)) {
        if ((lo_2 == 0u)) {
            float _e118 = d_3;
            float2 _e121 = asfloat(points.Load2(first_3*8));
            float2 _e124 = asfloat(points.Load2(first_3*8));
            float2 _e129 = asfloat(points.Load2((first_3 + 1u)*8));
            const float _e132 = zgx_cap(_e118, p_11, _e121, normalize((_e124 - _e129)), h_2, cap_1);
            d_3 = _e132;
        }
        if ((hi_2 == (count_1 - 1u))) {
            float2 e_2 = asfloat(points.Load2(((first_3 + count_1) - 1u)*8));
            float _e142 = d_3;
            float2 _e148 = asfloat(points.Load2(((first_3 + count_1) - 2u)*8));
            const float _e151 = zgx_cap(_e142, p_11, e_2, normalize((e_2 - _e148)), h_2, cap_1);
            d_3 = _e151;
        }
    }
    float _e155 = viewport.z;
    float aa_3 = max((1.0 / _e155), 0.5);
    color_2 = input_2.color;
    float _e162 = color_2.w;
    float _e164 = d_3;
    color_2.w = (_e162 * clamp((0.5 - (_e164 / aa_3)), 0.0, 1.0));
    if ((input_2.mask.x > 0.5)) {
        float _e176 = color_2.w;
        const float _e181 = region(input_2.mask.x, input_2.position.xy);
        color_2.w = (_e176 * _e181);
    }
    float4 _e185 = color_2;
    float _e188 = color_2.w;
    float _e191 = color_2.w;
    const float4 _e193 = tinted(input_2.mask.x, float4((_e185.xyz * _e188), _e191));
    return _e193;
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
        float s = viewport.z;
        float2 _e32 = p;
        float2 _e33 = p;
        float2 _e41 = p;
        float2 _e49 = p;
        float2 _e57 = p;
        float2 out_1 = ((_e57 == v.fade.xy) ? (floor(((_e49 * s) + (0.001).xx)) / (s).xx) : ((_e41 == (v.fade.xy + v.fade.zw)) ? (ceil(((_e33 * s) - (0.001).xx)) / (s).xx) : _e32));
        float2 _e68 = p;
        along = ((out_1 != _e68) ? ((out_1 - v.rect.xy) / v.rect.zw) : corner_1);
        p = out_1;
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
    const Out out_2 = ConstructOut(float4((((_e107 / _e110) * 2.0) - _e114), (_e116 - ((_e118 / _e121) * 2.0)), 0.0, _e127), (v.uv.xy + (_e131 * v.uv.zw)), v.color, _e137, v.fade, v.options, v.shape, v.border, v.mask);
    const VertexOutput_vs out_2_ = { out_2.uv, out_2.color, out_2.point_, out_2.fade, out_2.options, out_2.shape, out_2.border, out_2.mask, out_2.position };
    return out_2_;
}

float4 fs_polyline(FragmentInput_fs_polyline fragmentinput_fs_polyline) : SV_Target0
{
    Out v_1 = { fragmentinput_fs_polyline.position_3, fragmentinput_fs_polyline.uv_1, fragmentinput_fs_polyline.color_4, fragmentinput_fs_polyline.point_1, fragmentinput_fs_polyline.fade_1, fragmentinput_fs_polyline.options_1, fragmentinput_fs_polyline.shape_1, fragmentinput_fs_polyline.border_1, fragmentinput_fs_polyline.mask_1 };
    const float4 _e1 = zgx_polyline(v_1);
    return _e1;
}

Both ConstructBoth(float4 arg0, float4 arg1) {
    Both ret = (Both)0;
    ret.retained = arg0;
    ret.drawable = arg1;
    return ret;
}

Both fs_polyline_both(FragmentInput_fs_polyline_both fragmentinput_fs_polyline_both)
{
    Out v_2 = { fragmentinput_fs_polyline_both.position_4, fragmentinput_fs_polyline_both.uv_2, fragmentinput_fs_polyline_both.color_5, fragmentinput_fs_polyline_both.point_2, fragmentinput_fs_polyline_both.fade_2, fragmentinput_fs_polyline_both.options_2, fragmentinput_fs_polyline_both.shape_2, fragmentinput_fs_polyline_both.border_2, fragmentinput_fs_polyline_both.mask_2 };
    const float4 _e1 = zgx_polyline(v_2);
    const Both both = ConstructBoth(_e1, _e1);
    return both;
}
