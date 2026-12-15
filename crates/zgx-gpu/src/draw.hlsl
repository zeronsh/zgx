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

struct Basic {
    float4 position : SV_Position;
    float2 uv : LOC0;
    nointerpolation float4 color : LOC1;
    nointerpolation float texture_ : LOC2;
    nointerpolation float firmness : LOC3;
};

cbuffer viewport : register(b0) { float4 viewport; }
Texture2D<float4> atlas : register(t0);
ByteAddressBuffer regions : register(t1);
SamplerState tex_sampler : register(s0);

struct VertexOutput_vs {
    float2 uv_1 : LOC0;
    nointerpolation float4 color_2 : LOC1;
    float2 point_ : LOC2;
    nointerpolation float4 fade : LOC3;
    nointerpolation float4 options_1 : LOC4;
    nointerpolation float4 shape : LOC5;
    nointerpolation float4 border : LOC6;
    nointerpolation float4 mask : LOC7;
    float4 position_2 : SV_Position;
};

struct FragmentInput_fs {
    float2 uv_2 : LOC0;
    nointerpolation float4 color_3 : LOC1;
    float2 point_1 : LOC2;
    nointerpolation float4 fade_1 : LOC3;
    nointerpolation float4 options_2 : LOC4;
    nointerpolation float4 shape_1 : LOC5;
    nointerpolation float4 border_1 : LOC6;
    nointerpolation float4 mask_1 : LOC7;
    float4 position_3 : SV_Position;
};

struct FragmentInput_fs_plain {
    float2 uv_3 : LOC0;
    nointerpolation float4 color_4 : LOC1;
    float2 point_2 : LOC2;
    nointerpolation float4 fade_2 : LOC3;
    nointerpolation float4 options_3 : LOC4;
    nointerpolation float4 shape_2 : LOC5;
    nointerpolation float4 border_2 : LOC6;
    nointerpolation float4 mask_2 : LOC7;
    float4 position_4 : SV_Position;
};

struct FragmentInput_fs_both {
    float2 uv_4 : LOC0;
    nointerpolation float4 color_5 : LOC1;
    float2 point_3 : LOC2;
    nointerpolation float4 fade_3 : LOC3;
    nointerpolation float4 options_4 : LOC4;
    nointerpolation float4 shape_3 : LOC5;
    nointerpolation float4 border_3 : LOC6;
    nointerpolation float4 mask_3 : LOC7;
    float4 position_5 : SV_Position;
};

struct VertexOutput_vs_basic {
    float2 uv_5 : LOC0;
    nointerpolation float4 color_6 : LOC1;
    nointerpolation float texture_ : LOC2;
    nointerpolation float firmness_1 : LOC3;
    float4 position_6 : SV_Position;
};

struct FragmentInput_fs_basic {
    float2 uv_6 : LOC0;
    nointerpolation float4 color_7 : LOC1;
    nointerpolation float texture_1 : LOC2;
    nointerpolation float firmness_2 : LOC3;
    float4 position_7 : SV_Position;
};

struct FragmentInput_fs_basic_both {
    float2 uv_7 : LOC0;
    nointerpolation float4 color_8 : LOC1;
    nointerpolation float texture_2 : LOC2;
    nointerpolation float firmness_3 : LOC3;
    float4 position_8 : SV_Position;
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

float shadow_outside(Out v_6)
{
    float spread = v_6.mask.y;
    float4 box_1 = float4(((v_6.fade.xy - v_6.uv) + (spread).xx), (v_6.fade.zw - ((2.0 * spread)).xx));
    float4 radii = ((v_6.border > ZeroValuefloat4()) ? (v_6.border - (spread).xxxx) : (v_6.shape.x).xxxx);
    const float _e29 = rounded(box_1, radii, 0.0, v_6.point_);
    return (1.0 - _e29);
}

float edge_blur(float d, float sigma)
{
    float x = (d / (sigma * 1.4142135));
    float x2_ = (x * x);
    float e = (sign(x) * sqrt((1.0 - exp(((-(x2_) * (1.2732395 + (0.147 * x2_))) / (1.0 + (0.147 * x2_)))))));
    return (0.5 - (0.5 * e));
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
    Out v_7 = (Out)0;
    float4 color_1 = (float4)0;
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

    v_7 = input;
    float _e7 = v_7.options.z;
    if ((_e7 < 0.5)) {
        float4 _e12 = v_7.position;
        float _e16 = viewport.z;
        v_7.point_ = (_e12.xy / (_e16).xx);
    }
    float4 _e20 = v_7.color;
    color_1 = _e20;
    float _e24 = v_7.options.z;
    if ((_e24 < 0.5)) {
        float _e31 = v_7.shape.w;
        if (!((_e31 > 0.5))) {
            float _e39 = v_7.shape.z;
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
        float4 _e47 = v_7.position;
        float4 _e50 = v_7.fade;
        const float2 _e51 = centred(_e47.xy, _e50);
        bool right = (_e51.x > 0.0);
        bool bottom = (_e51.y > 0.0);
        float _e60 = v_7.shape.x;
        corner = _e60;
        float _e64 = v_7.options.w;
        if ((_e64 > 0.5)) {
            float _e69 = v_7.border.x;
            float _e72 = v_7.border.y;
            float _e76 = v_7.border.w;
            float _e79 = v_7.border.z;
            corner = (bottom ? (right ? _e79 : _e76) : (right ? _e72 : _e69));
        }
        float _e82 = corner;
        float _e86 = v_7.fade.z;
        float _e89 = v_7.fade.w;
        float radius_1 = clamp(_e82, 0.0, (min(_e86, _e89) * 0.5));
        float4 _e96 = v_7.fade;
        float2 q_1 = (abs(_e51) - ((_e96.zw * 0.5) - (radius_1).xx));
        if (tiles) {
            float _e107 = v_7.shape.y;
            local_5 = (_e107 > 0.0);
        } else {
            local_5 = false;
        }
        bool _e111 = local_5;
        if (_e111) {
            float _e116 = v_7.shape.z;
            local_6 = (_e116 > 0.0);
        } else {
            local_6 = false;
        }
        bool _e120 = local_6;
        if (_e120) {
            float _e125 = v_7.shape.w;
            local_7 = (_e125 < 1.5);
        } else {
            local_7 = false;
        }
        bool _e129 = local_7;
        if (_e129) {
            float _e137 = v_7.shape.y;
            float _e144 = v_7.shape.z;
            float _e152 = v_7.shape.z;
            float _e160 = v_7.shape.y;
            float4 _e164 = v_7.options;
            float4 _e172 = atlas.SampleLevel(tex_sampler, ((((float2(float(right), float(bottom)) * (_e137 + 1.0)) + (saturate(((((radius_1 + (4.0 * _e144))).xx - q_1) / ((radius_1 + (8.0 * _e152))).xx)) * _e160)) - _e164.xy) / float2(NagaDimensions2D(atlas))), 0.0);
            float held = dot(_e172.wy, float2(0.99610895, 0.0038910506));
            float d_2 = ((length(max(q_1, ZeroValuefloat2())) + min(max(q_1.x, q_1.y), 0.0)) - radius_1);
            float _e189 = color_1.w;
            Out _e190 = v_7;
            const float _e191 = shadow_outside(_e190);
            float _e194 = v_7.shape.z;
            const float _e195 = edge_blur(d_2, _e194);
            float _e201 = v_7.options.w;
            color_1.w = (_e189 * (_e191 * saturate((held + ((_e201 > 1.5) ? 0.0 : (_e195 - 0.5))))));
        } else {
            float2 outside = max(q_1, ZeroValuefloat2());
            float reach = length(outside);
            float distance_ = ((reach + min(max(q_1.x, q_1.y), 0.0)) - radius_1);
            float2 gradient = ((reach > 0.0) ? (outside / (max(reach, 1e-20)).xx) : ((q_1.x > q_1.y) ? float2(1.0, 0.0) : float2(0.0, 1.0)));
            float _e238 = viewport.z;
            float2 slope = (gradient / (_e238).xx);
            float _e243 = v_7.shape.y;
            if ((_e243 < 0.0)) {
                float _e248 = v_7.shape.x;
                uint a_1 = naga_f2u32(_e248);
                float _e252 = v_7.shape.z;
                uint b_2 = naga_f2u32(_e252);
                float4 sides = (float4(float((a_1 & 4095u)), float((a_1 >> 12u)), float((b_2 & 4095u)), float((b_2 >> 12u))) / (16.0).xxxx);
                float across = (right ? sides.y : sides.w);
                float down = (bottom ? sides.z : sides.x);
                float4 _e277 = v_7.fade;
                float4 _e282 = v_7.fade;
                float4 box_2 = float4((_e277.xy + sides.wx), max(((_e282.zw - sides.wx) - sides.yz), ZeroValuefloat2()));
                float inner_radius = clamp((radius_1 - ((across + down) * 0.5)), 0.0, (min(box_2.z, box_2.w) * 0.5));
                float4 _e303 = v_7.position;
                const float2 _e305 = centred(_e303.xy, box_2);
                float2 iq = (abs(_e305) - ((box_2.zw * 0.5) - (inner_radius).xx));
                float inside = ((length(max(iq, ZeroValuefloat2())) + min(max(iq.x, iq.y), 0.0)) - inner_radius);
                float aa = length(slope);
                if ((box_2.z > 0.0)) {
                    local_8 = (box_2.w > 0.0);
                } else {
                    local_8 = false;
                }
                bool _e338 = local_8;
                float hollow = (_e338 ? saturate((0.5 - (inside / aa))) : 0.0);
                float _e341 = color_1.w;
                color_1.w = (_e341 * max((saturate((0.5 - (distance_ / aa))) - hollow), 0.0));
            } else {
                float _e352 = v_7.shape.z;
                if ((_e352 > 0.0)) {
                    float _e357 = v_7.shape.w;
                    if ((_e357 < 1.5)) {
                        float _e361 = color_1.w;
                        Out _e362 = v_7;
                        const float _e363 = shadow_outside(_e362);
                        color_1.w = (_e361 * _e363);
                    }
                    float _e366 = color_1.w;
                    float _e369 = v_7.shape.z;
                    const float _e370 = edge_blur(distance_, _e369);
                    color_1.w = (_e366 * _e370);
                } else {
                    float dx = slope.x;
                    float dy = slope.y;
                    float _e383 = viewport.z;
                    float aa_1 = max(((radius_1 <= 0.0) ? max(dx, dy) : length(slope)), min(0.5, (1.0 / _e383)));
                    float outer = saturate((0.5 - (distance_ / aa_1)));
                    float _e394 = v_7.shape.y;
                    float inner = saturate((0.5 - ((distance_ + _e394) / aa_1)));
                    float _e401 = v_7.border.w;
                    float ba = (_e401 * (outer - inner));
                    float _e405 = color_1.w;
                    float fa = (_e405 * (outer - ba));
                    float alpha = (ba + fa);
                    float4 _e411 = v_7.border;
                    float4 _e414 = color_1;
                    float3 rgb_2 = ((alpha > 0.0) ? (((_e411.xyz * ba) + (_e414.xyz * fa)) / (max(alpha, 1e-5)).xxx) : ZeroValuefloat3());
                    color_1 = float4(rgb_2, alpha);
                }
            }
        }
    }
    float _e434 = v_7.options.y;
    if ((_e434 > 0.5)) {
        tex = given;
        if (!(has_texel)) {
            float2 _e442 = v_7.uv;
            float4 _e444 = atlas.SampleBias(tex_sampler, _e442, -0.5);
            tex = _e444;
        }
        float _e447 = v_7.options.y;
        if ((_e447 > 1.5)) {
            premultiplied_1 = true;
            float4 _e451 = color_1;
            float4 _e453 = tex;
            float _e457 = color_1.w;
            rgb = ((_e451.xyz * _e453.xyz) * _e457);
            float _e461 = color_1.w;
            float _e463 = tex.w;
            color_1.w = (_e461 * _e463);
        } else {
            float4 _e465 = color_1;
            float4 _e467 = tex;
            float _e471 = color_1.w;
            float _e473 = tex.w;
            float _e476 = v_7.options.y;
            float4 _e477 = color_1;
            const float _e479 = firmness(_e476, _e477.xyz);
            const float _e480 = firm(_e473, _e479);
            color_1 = float4((_e465.xyz * _e467.xyz), (_e471 * _e480));
        }
    }
    float _e485 = v_7.options.x;
    if ((_e485 > 0.0)) {
        float2 _e489 = v_7.point_;
        float4 _e491 = v_7.fade;
        float4 _e495 = v_7.fade;
        float4 _e498 = v_7.fade;
        float2 _e502 = v_7.point_;
        float2 distance_1 = min((_e489 - _e491.xy), ((_e495.xy + _e498.zw) - _e502));
        float _e510 = v_7.options.x;
        float f_1 = saturate((min(distance_1.x, distance_1.y) / _e510));
        float _e514 = color_1.w;
        color_1.w = (_e514 * f_1);
        float _e516 = scale;
        scale = (_e516 * f_1);
    }
    float _e520 = v_7.mask.x;
    if ((_e520 > 0.5)) {
        float _e525 = v_7.mask.x;
        float4 _e527 = v_7.position;
        const float _e529 = region(_e525, _e527.xy);
        float _e531 = color_1.w;
        color_1.w = (_e531 * _e529);
        float _e533 = scale;
        scale = (_e533 * _e529);
    }
    float _e537 = v_7.mask.x;
    float4 _e538 = color_1;
    float _e541 = color_1.w;
    float _e544 = color_1.w;
    float3 _e546 = rgb;
    float _e547 = scale;
    float _e550 = color_1.w;
    bool _e552 = premultiplied_1;
    const float4 _e554 = tinted(_e537, (_e552 ? float4((_e546 * _e547), _e550) : float4((_e538.xyz * _e541), _e544)));
    return _e554;
}

float4 shade(Out input_1)
{
    const float4 _e4 = shade_texel(input_1, ZeroValuefloat4(), false, true);
    return _e4;
}

float4 basic(Basic v_8)
{
    if ((v_8.texture_ > 0.5)) {
        float4 tex_1 = atlas.SampleBias(tex_sampler, v_8.uv, -0.5);
        const float _e13 = firm(tex_1.w, v_8.firmness);
        float a_2 = (v_8.color.w * _e13);
        return float4(((v_8.color.xyz * tex_1.xyz) * ((v_8.texture_ > 1.5) ? v_8.color.w : a_2)), a_2);
    }
    return float4((v_8.color.xyz * v_8.color.w), v_8.color.w);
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
        float2 out_ = ((_e57 == v.fade.xy) ? (floor(((_e49 * s) + (0.001).xx)) / (s).xx) : ((_e41 == (v.fade.xy + v.fade.zw)) ? (ceil(((_e33 * s) - (0.001).xx)) / (s).xx) : _e32));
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

float4 fs(FragmentInput_fs fragmentinput_fs) : SV_Target0
{
    Out v_1 = { fragmentinput_fs.position_3, fragmentinput_fs.uv_2, fragmentinput_fs.color_3, fragmentinput_fs.point_1, fragmentinput_fs.fade_1, fragmentinput_fs.options_2, fragmentinput_fs.shape_1, fragmentinput_fs.border_1, fragmentinput_fs.mask_1 };
    const float4 _e1 = shade(v_1);
    return _e1;
}

float4 fs_plain(FragmentInput_fs_plain fragmentinput_fs_plain) : SV_Target0
{
    Out v_2 = { fragmentinput_fs_plain.position_4, fragmentinput_fs_plain.uv_3, fragmentinput_fs_plain.color_4, fragmentinput_fs_plain.point_2, fragmentinput_fs_plain.fade_2, fragmentinput_fs_plain.options_3, fragmentinput_fs_plain.shape_2, fragmentinput_fs_plain.border_2, fragmentinput_fs_plain.mask_2 };
    const float4 _e4 = shade_texel(v_2, ZeroValuefloat4(), false, false);
    return _e4;
}

Both ConstructBoth(float4 arg0, float4 arg1) {
    Both ret = (Both)0;
    ret.retained = arg0;
    ret.drawable = arg1;
    return ret;
}

Both fs_both(FragmentInput_fs_both fragmentinput_fs_both)
{
    Out v_3 = { fragmentinput_fs_both.position_5, fragmentinput_fs_both.uv_4, fragmentinput_fs_both.color_5, fragmentinput_fs_both.point_3, fragmentinput_fs_both.fade_3, fragmentinput_fs_both.options_4, fragmentinput_fs_both.shape_3, fragmentinput_fs_both.border_3, fragmentinput_fs_both.mask_3 };
    const float4 _e1 = shade(v_3);
    const Both both = ConstructBoth(_e1, _e1);
    return both;
}

VertexOutput_vs_basic vs_basic(float4 rect : LOC0, float4 uv : LOC1, float4 color : LOC2, float4 options : LOC4, uint i_1 : SV_VertexID)
{
    Basic o = (Basic)0;

    float2 corner_2 = float2(float((i_1 & 1u)), float((i_1 >> 1u)));
    float2 p_4 = (rect.xy + (corner_2 * rect.zw));
    float _e21 = viewport.x;
    float _e31 = viewport.y;
    o.position = float4((((p_4.x / _e21) * 2.0) - 1.0), (1.0 - ((p_4.y / _e31) * 2.0)), 0.0, 1.0);
    o.uv = (uv.xy + (corner_2 * uv.zw));
    o.color = color;
    o.texture_ = options.y;
    const float _e50 = firmness(options.y, color.xyz);
    o.firmness = _e50;
    Basic _e51 = o;
    const Basic basic_1 = _e51;
    const VertexOutput_vs_basic basic_1_ = { basic_1.uv, basic_1.color, basic_1.texture_, basic_1.firmness, basic_1.position };
    return basic_1_;
}

float4 fs_basic(FragmentInput_fs_basic fragmentinput_fs_basic) : SV_Target0
{
    Basic v_4 = { fragmentinput_fs_basic.position_7, fragmentinput_fs_basic.uv_6, fragmentinput_fs_basic.color_7, fragmentinput_fs_basic.texture_1, fragmentinput_fs_basic.firmness_2 };
    const float4 _e1 = basic(v_4);
    return _e1;
}

Both fs_basic_both(FragmentInput_fs_basic_both fragmentinput_fs_basic_both)
{
    Basic v_5 = { fragmentinput_fs_basic_both.position_8, fragmentinput_fs_basic_both.uv_7, fragmentinput_fs_basic_both.color_8, fragmentinput_fs_basic_both.texture_2, fragmentinput_fs_basic_both.firmness_3 };
    const float4 _e1 = basic(v_5);
    const Both both_1 = ConstructBoth(_e1, _e1);
    return both_1;
}
