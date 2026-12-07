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

struct FragmentInput_fs_both {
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

struct VertexOutput_vs_basic {
    float2 uv_4 : LOC0;
    nointerpolation float4 color_5 : LOC1;
    nointerpolation float texture_ : LOC2;
    nointerpolation float firmness_1 : LOC3;
    float4 position_5 : SV_Position;
};

struct FragmentInput_fs_basic {
    float2 uv_5 : LOC0;
    nointerpolation float4 color_6 : LOC1;
    nointerpolation float texture_1 : LOC2;
    nointerpolation float firmness_2 : LOC3;
    float4 position_6 : SV_Position;
};

struct FragmentInput_fs_basic_both {
    float2 uv_6 : LOC0;
    nointerpolation float4 color_7 : LOC1;
    nointerpolation float texture_2 : LOC2;
    nointerpolation float firmness_3 : LOC3;
    float4 position_7 : SV_Position;
};

struct FragmentInput_zgx_image_effect {
    float2 uv_7 : LOC0;
    nointerpolation float4 color_8 : LOC1;
    float2 point_3 : LOC2;
    nointerpolation float4 fade_3 : LOC3;
    nointerpolation float4 options_4 : LOC4;
    nointerpolation float4 shape_3 : LOC5;
    nointerpolation float4 border_3 : LOC6;
    nointerpolation float4 mask_3 : LOC7;
    float4 position_8 : SV_Position;
};

float firmness(float options_y, float3 text)
{
    bool local = (bool)0;

    if (!((options_y < 1.1))) {
        local = (options_y > 1.5);
    } else {
        local = true;
    }
    bool _e10 = local;
    if (_e10) {
        return 0.0;
    }
    return clamp((dot(text, float3(0.2126, 0.7152, 0.0722)) * 2.0), 0.0, 1.0);
}

float firm(float a, float k)
{
    return (a + (((k * 0.67) * a) * (1.0 - a)));
}

float rounded(float4 b, float4 r, float feather, float2 p)
{
    if ((b.z < 0.0)) {
        return 1.0;
    }
    float2 half_ = (b.zw * 0.5);
    float2 q = ((p - b.xy) - half_);
    float radius_1 = ((q.y < 0.0) ? ((q.x > 0.0) ? r.y : r.x) : ((q.x > 0.0) ? r.z : r.w));
    float2 d_1 = ((abs(q) - half_) + (radius_1).xx);
    float sdf = ((length(max(d_1, (0.0).xx)) + min(max(d_1.x, d_1.y), 0.0)) - radius_1);
    if ((feather > 0.0)) {
        float t = clamp((-(sdf) / feather), 0.0, 1.0);
        return ((t * t) * (3.0 - (2.0 * t)));
    }
    float _e60 = viewport.z;
    return clamp((0.5 - (sdf * _e60)), 0.0, 1.0);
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
    bool local_1 = (bool)0;

    if ((index < 0.5)) {
        return premultiplied;
    }
    Region g = ConstructRegion(asfloat(regions.Load4((naga_f2u32(index) - 1u)*160+0)), asfloat(regions.Load4((naga_f2u32(index) - 1u)*160+16)), asfloat(regions.Load4((naga_f2u32(index) - 1u)*160+32)), asfloat(regions.Load4((naga_f2u32(index) - 1u)*160+48)), asfloat(regions.Load4((naga_f2u32(index) - 1u)*160+64)), asfloat(regions.Load4((naga_f2u32(index) - 1u)*160+80)), asfloat(regions.Load4((naga_f2u32(index) - 1u)*160+96)), asfloat(regions.Load4((naga_f2u32(index) - 1u)*160+112)), asfloat(regions.Load4((naga_f2u32(index) - 1u)*160+128)), asfloat(regions.Load4((naga_f2u32(index) - 1u)*160+144)));
    if (!((g.tint.x < 0.5))) {
        local_1 = (premultiplied.w <= 0.0);
    } else {
        local_1 = true;
    }
    bool _e21 = local_1;
    if (_e21) {
        return premultiplied;
    }
    float4 c_1 = float4((premultiplied.xyz / (premultiplied.w).xxx), 1.0);
    float3 rgb_1 = clamp(float3(dot(g.color0_, c_1), dot(g.color1_, c_1), dot(g.color2_, c_1)), (0.0).xxx, (1.0).xxx);
    return float4((rgb_1 * premultiplied.w), premultiplied.w);
}

float faded(float4 b_1, float4 f, float2 p_1)
{
    float4 t_1 = clamp((float4((p_1.y - b_1.y), (b_1.z - p_1.x), (b_1.w - p_1.y), (p_1.x - b_1.x)) / f), (0.0).xxxx, (1.0).xxxx);
    float4 k_2 = ((f > (0.0).xxxx) ? ((t_1 * t_1) * ((3.0).xxxx - (2.0 * t_1))) : (1.0).xxxx);
    return (((k_2.x * k_2.y) * k_2.z) * k_2.w);
}

float region(float index_1, float2 position_1)
{
    float k_1 = (float)0;

    Region g_1 = ConstructRegion(asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+0)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+16)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+32)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+48)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+64)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+80)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+96)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+112)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+128)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+144)));
    float _e10 = viewport.z;
    float2 p_2 = (position_1 / (_e10).xx);
    const float _e17 = rounded(g_1.round0_, g_1.radii0_, g_1.tint.y, p_2);
    const float _e22 = rounded(g_1.round1_, g_1.radii1_, g_1.tint.z, p_2);
    k_1 = (_e17 * _e22);
    float _e25 = k_1;
    const float _e28 = faded(g_1.fade_box, g_1.fade, p_2);
    k_1 = (_e25 * _e28);
    if ((g_1.tint.w > 0.5)) {
        Region o_2 = ConstructRegion(asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+0)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+16)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+32)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+48)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+64)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+80)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+96)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+112)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+128)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+144)));
        float _e42 = k_1;
        const float _e45 = faded(o_2.fade_box, o_2.fade, p_2);
        k_1 = (_e42 * _e45);
    }
    float _e47 = k_1;
    return _e47;
}

float2 shadow_erf(float2 x)
{
    float2 z = abs(x);
    float2 d_2 = ((1.0).xx + (z * ((0.07052308).xx + (z * ((0.04228201).xx + (z * ((0.009270527).xx + (z * ((0.0001520143).xx + (z * ((0.0002765672).xx + (z * 4.30638e-5))))))))))));
    float2 d2_ = (d_2 * d_2);
    float2 d4_ = (d2_ * d2_);
    float2 d8_ = (d4_ * d4_);
    return (sign(x) * ((1.0).xx - ((1.0).xx / (d8_ * d8_))));
}

float shadow_notch(float2 d, float radius, float sigma, float2 origin, float side, float2 size)
{
    bool local_2 = (bool)0;

    if (!((radius <= 0.0))) {
        local_2 = (max(d.x, d.y) >= (radius + (3.0 * sigma)));
    } else {
        local_2 = true;
    }
    bool _e19 = local_2;
    if (_e19) {
        return 0.0;
    }
    float2 t_2 = ((clamp(((d + ((3.0 * sigma)).xx) / ((radius + (6.0 * sigma))).xx), (0.0).xx, (1.0).xx) * (side - 1.0)) + (0.5).xx);
    float4 s = atlas.SampleLevel(tex_sampler, ((origin + t_2) / size), 0.0);
    return ((s.w * 0.99610895) + (s.y * 0.0038910506));
}

uint2 NagaDimensions2D(Texture2D<float4> tex)
{
    uint4 ret;
    tex.GetDimensions(0, ret.x, ret.y, ret.z);
    return ret.xy;
}

float shadow_tiled(float2 at, float4 box, float4 radii, float sigma_1, float tile)
{
    float2 ef = (1.0).xx;
    float cover = (float)0;
    bool local_3 = (bool)0;

    float _e12 = viewport.z;
    float2 middle = (round((((box.xy + (box.zw * 0.5)) * _e12) * 64.0)) / (64.0).xx);
    float _e23 = viewport.z;
    float2 p_3 = ((at - middle) / (_e23).xx);
    float2 half_1 = (box.zw * 0.5);
    float4 into = float4((p_3.x + half_1.x), (half_1.x - p_3.x), (p_3.y + half_1.y), (half_1.y - p_3.y));
    float2 near = min(into.xz, into.yw);
    float2 far = max(into.xz, into.yw);
    float a_1 = (0.70710677 / sigma_1);
    float4 r_1 = min(radii, (min(half_1.x, half_1.y)).xxxx);
    float reach = (max(max(r_1.x, r_1.y), max(r_1.z, r_1.w)) + (3.0 * sigma_1));
    float lo = min(near.x, near.y);
    if ((min(min(far.x, far.y), max(near.x, near.y)) >= max(reach, (4.1 * sigma_1)))) {
        const float2 _e81 = shadow_erf(((lo * a_1)).xx);
        return (0.5 + (0.5 * _e81.x));
    }
    const float2 _e88 = shadow_erf((near * a_1));
    if (((min(far.x, far.y) * a_1) < 2.9)) {
        const float2 _e99 = shadow_erf((far * a_1));
        ef = _e99;
    }
    float _e102 = ef.x;
    float _e108 = ef.y;
    cover = ((0.25 * (_e88.x + _e102)) * (_e88.y + _e108));
    uint k_3 = (naga_f2u32(tile) - 1u);
    float side_1 = (float((((k_3 >> 20u) & 3u) + 1u)) * 32.0);
    float2 origin_1 = (float2(float(((k_3 >> 10u) & 1023u)), float((k_3 & 1023u))) * 2.0);
    float apart = (((k_3 & 4194304u) != 0u) ? 0.0 : side_1);
    float2 size_1 = float2(NagaDimensions2D(atlas));
    if ((far.x >= reach)) {
        local_3 = (far.y >= reach);
    } else {
        local_3 = false;
    }
    bool _e151 = local_3;
    if (_e151) {
        bool right = (p_3.x > 0.0);
        bool bottom = (p_3.y > 0.0);
        float radius_2 = (bottom ? (right ? r_1.z : r_1.w) : (right ? r_1.y : r_1.x));
        float _e165 = cover;
        const float _e172 = shadow_notch(near, radius_2, sigma_1, (origin_1 + (bool2(right, bottom) ? (apart).xx : (0.0).xx)), side_1, size_1);
        cover = (_e165 - _e172);
    } else {
        float _e174 = cover;
        const float _e177 = shadow_notch(into.xz, r_1.x, sigma_1, origin_1, side_1, size_1);
        cover = (_e174 - _e177);
        float _e179 = cover;
        const float _e185 = shadow_notch(into.yz, r_1.y, sigma_1, (origin_1 + float2(apart, 0.0)), side_1, size_1);
        cover = (_e179 - _e185);
        float _e187 = cover;
        const float _e192 = shadow_notch(into.yw, r_1.z, sigma_1, (origin_1 + (apart).xx), side_1, size_1);
        cover = (_e187 - _e192);
        float _e194 = cover;
        const float _e200 = shadow_notch(into.xw, r_1.w, sigma_1, (origin_1 + float2(0.0, apart)), side_1, size_1);
        cover = (_e194 - _e200);
    }
    float _e202 = cover;
    return max(_e202, 0.0);
}

float shadow_outside(Out v_6)
{
    float spread = v_6.mask.y;
    float4 box_2 = float4(((v_6.fade.xy - v_6.uv) + (spread).xx), (v_6.fade.zw - ((2.0 * spread)).xx));
    float4 radii_1 = ((v_6.border > (0.0).xxxx) ? (v_6.border - (spread).xxxx) : (v_6.shape.x).xxxx);
    const float _e29 = rounded(box_2, radii_1, 0.0, v_6.point_);
    return (1.0 - _e29);
}

float2 centred(float2 at_1, float4 box_1)
{
    float _e9 = viewport.z;
    float2 middle_1 = (round((((box_1.xy + (box_1.zw * 0.5)) * _e9) * 64.0)) / (64.0).xx);
    float _e21 = viewport.z;
    return (abs((at_1 - middle_1)) / (_e21).xx);
}

float4 shade_texel(Out input_1, float4 given, bool has_texel)
{
    Out v_7 = (Out)0;
    float4 color_1 = (float4)0;
    bool local_4 = (bool)0;
    bool local_5 = (bool)0;
    bool local_6 = (bool)0;
    bool local_7 = (bool)0;
    bool local_8 = (bool)0;
    float corner = (float)0;
    bool local_9 = (bool)0;
    bool premultiplied_1 = false;
    float3 rgb = (0.0).xxx;
    float scale = 1.0;
    float4 tex_1 = (float4)0;

    v_7 = input_1;
    float _e6 = v_7.options.z;
    if ((_e6 < 0.5)) {
        float4 _e11 = v_7.position;
        float _e15 = viewport.z;
        v_7.point_ = (_e11.xy / (_e15).xx);
    }
    float4 _e19 = v_7.color;
    color_1 = _e19;
    float _e23 = v_7.options.z;
    if ((_e23 < 0.5)) {
        float _e30 = v_7.shape.z;
        local_4 = (_e30 > 0.0);
    } else {
        local_4 = false;
    }
    bool _e34 = local_4;
    if (_e34) {
        float _e39 = v_7.shape.y;
        local_5 = (_e39 > 0.5);
    } else {
        local_5 = false;
    }
    bool _e43 = local_5;
    if (_e43) {
        float _e48 = v_7.shape.w;
        local_6 = (_e48 < 1.5);
    } else {
        local_6 = false;
    }
    bool _e52 = local_6;
    if (_e52) {
        float _e54 = color_1.w;
        Out _e55 = v_7;
        const float _e56 = shadow_outside(_e55);
        float4 _e58 = v_7.position;
        float4 _e61 = v_7.fade;
        float4 _e63 = v_7.border;
        float _e66 = v_7.shape.z;
        float _e69 = v_7.shape.y;
        const float _e70 = shadow_tiled(_e58.xy, _e61, _e63, _e66, _e69);
        color_1.w = (_e54 * (_e56 * _e70));
    } else {
        float _e75 = v_7.options.z;
        if ((_e75 < 0.5)) {
            float _e82 = v_7.shape.w;
            if (!((_e82 > 0.5))) {
                float _e90 = v_7.shape.z;
                local_8 = (_e90 > 0.0);
            } else {
                local_8 = true;
            }
            bool _e94 = local_8;
            local_7 = _e94;
        } else {
            local_7 = false;
        }
        bool _e96 = local_7;
        if (_e96) {
            float _e99 = v_7.point_.x;
            float _e102 = v_7.fade.x;
            float _e105 = v_7.fade.z;
            bool right_1 = (_e99 > (_e102 + (_e105 * 0.5)));
            float _e112 = v_7.point_.y;
            float _e115 = v_7.fade.y;
            float _e118 = v_7.fade.w;
            bool bottom_1 = (_e112 > (_e115 + (_e118 * 0.5)));
            float _e125 = v_7.shape.x;
            corner = _e125;
            float _e129 = v_7.options.w;
            if ((_e129 > 0.5)) {
                float _e134 = v_7.border.x;
                float _e137 = v_7.border.y;
                float _e141 = v_7.border.w;
                float _e144 = v_7.border.z;
                corner = (bottom_1 ? (right_1 ? _e144 : _e141) : (right_1 ? _e137 : _e134));
            }
            float _e147 = corner;
            float _e150 = v_7.fade.z;
            float _e153 = v_7.fade.w;
            float radius_3 = clamp(_e147, 0.0, (min(_e150, _e153) * 0.5));
            float4 _e160 = v_7.position;
            float4 _e163 = v_7.fade;
            const float2 _e164 = centred(_e160.xy, _e163);
            float4 _e166 = v_7.fade;
            float2 q_1 = (_e164 - ((_e166.zw * 0.5) - (radius_3).xx));
            float2 outside = max(q_1, (0.0).xx);
            float reach_1 = length(outside);
            float distance_ = ((reach_1 + min(max(q_1.x, q_1.y), 0.0)) - radius_3);
            float2 gradient = ((reach_1 > 0.0) ? (outside / (max(reach_1, 1e-20)).xx) : ((q_1.x > q_1.y) ? float2(1.0, 0.0) : float2(0.0, 1.0)));
            float _e203 = viewport.z;
            float2 slope = (gradient / (_e203).xx);
            float _e208 = v_7.shape.y;
            if ((_e208 < 0.0)) {
                float _e213 = v_7.shape.x;
                uint a_2 = naga_f2u32(_e213);
                float _e217 = v_7.shape.z;
                uint b_2 = naga_f2u32(_e217);
                float4 sides = (float4(float((a_2 & 4095u)), float((a_2 >> 12u)), float((b_2 & 4095u)), float((b_2 >> 12u))) / (16.0).xxxx);
                float across = (right_1 ? sides.y : sides.w);
                float down = (bottom_1 ? sides.z : sides.x);
                float4 _e242 = v_7.fade;
                float4 _e247 = v_7.fade;
                float4 box_3 = float4((_e242.xy + sides.wx), max(((_e247.zw - sides.wx) - sides.yz), (0.0).xx));
                float inner_radius = clamp((radius_3 - ((across + down) * 0.5)), 0.0, (min(box_3.z, box_3.w) * 0.5));
                float4 _e269 = v_7.position;
                const float2 _e271 = centred(_e269.xy, box_3);
                float2 iq = (_e271 - ((box_3.zw * 0.5) - (inner_radius).xx));
                float inside = ((length(max(iq, (0.0).xx)) + min(max(iq.x, iq.y), 0.0)) - inner_radius);
                float aa = max((slope.x + slope.y), 0.5);
                if ((box_3.z > 0.0)) {
                    local_9 = (box_3.w > 0.0);
                } else {
                    local_9 = false;
                }
                bool _e309 = local_9;
                float hollow = (_e309 ? clamp((0.5 - (inside / aa)), 0.0, 1.0) : 0.0);
                float _e313 = color_1.w;
                color_1.w = (_e313 * max((clamp((0.5 - (distance_ / aa)), 0.0, 1.0) - hollow), 0.0));
            } else {
                float _e326 = v_7.shape.z;
                if ((_e326 > 0.0)) {
                    float _e331 = v_7.shape.w;
                    if ((_e331 < 1.5)) {
                        float _e335 = color_1.w;
                        Out _e336 = v_7;
                        const float _e337 = shadow_outside(_e336);
                        color_1.w = (_e335 * _e337);
                    }
                    float _e341 = v_7.shape.z;
                    float x_1 = (distance_ / (_e341 * 1.4142135));
                    float x2_ = (x_1 * x_1);
                    float e = (sign(x_1) * sqrt((1.0 - exp(((-(x2_) * (1.2732395 + (0.147 * x2_))) / (1.0 + (0.147 * x2_)))))));
                    float _e364 = color_1.w;
                    color_1.w = (_e364 * (0.5 - (0.5 * e)));
                } else {
                    float dx = slope.x;
                    float dy = slope.y;
                    float aa_1 = max(((radius_3 <= 0.0) ? max(dx, dy) : (dx + dy)), 0.5);
                    float outer = clamp((0.5 - (distance_ / aa_1)), 0.0, 1.0);
                    float _e387 = v_7.shape.y;
                    float inner = clamp((0.5 - ((distance_ + _e387) / aa_1)), 0.0, 1.0);
                    float _e397 = v_7.border.w;
                    float ba = (_e397 * (outer - inner));
                    float _e401 = color_1.w;
                    float fa = (_e401 * (outer - ba));
                    float alpha = (ba + fa);
                    float4 _e406 = v_7.border;
                    float4 _e409 = color_1;
                    float3 rgb_2 = ((alpha > 0.0) ? (((_e406.xyz * ba) + (_e409.xyz * fa)) / (max(alpha, 1e-5)).xxx) : (0.0).xxx);
                    color_1 = float4(rgb_2, alpha);
                }
            }
        }
    }
    float _e432 = v_7.options.y;
    if ((_e432 > 0.5)) {
        tex_1 = given;
        if (!(has_texel)) {
            float2 _e440 = v_7.uv;
            float4 _e441 = atlas.Sample(tex_sampler, _e440);
            tex_1 = _e441;
        }
        float _e444 = v_7.options.y;
        if ((_e444 > 1.5)) {
            premultiplied_1 = true;
            float4 _e448 = color_1;
            float4 _e450 = tex_1;
            float _e454 = color_1.w;
            rgb = ((_e448.xyz * _e450.xyz) * _e454);
            float _e458 = color_1.w;
            float _e460 = tex_1.w;
            color_1.w = (_e458 * _e460);
        } else {
            float4 _e462 = color_1;
            float4 _e464 = tex_1;
            float _e468 = color_1.w;
            float _e470 = tex_1.w;
            float _e473 = v_7.options.y;
            float4 _e474 = color_1;
            const float _e476 = firmness(_e473, _e474.xyz);
            const float _e477 = firm(_e470, _e476);
            color_1 = float4((_e462.xyz * _e464.xyz), (_e468 * _e477));
        }
    }
    float _e482 = v_7.options.x;
    if ((_e482 > 0.0)) {
        float2 _e486 = v_7.point_;
        float4 _e488 = v_7.fade;
        float4 _e492 = v_7.fade;
        float4 _e495 = v_7.fade;
        float2 _e499 = v_7.point_;
        float2 distance_1 = min((_e486 - _e488.xy), ((_e492.xy + _e495.zw) - _e499));
        float _e507 = v_7.options.x;
        float f_1 = clamp((min(distance_1.x, distance_1.y) / _e507), 0.0, 1.0);
        float _e513 = color_1.w;
        color_1.w = (_e513 * f_1);
        float _e515 = scale;
        scale = (_e515 * f_1);
    }
    float _e519 = v_7.mask.x;
    if ((_e519 > 0.5)) {
        float _e524 = v_7.mask.x;
        float4 _e526 = v_7.position;
        const float _e528 = region(_e524, _e526.xy);
        float _e530 = color_1.w;
        color_1.w = (_e530 * _e528);
        float _e532 = scale;
        scale = (_e532 * _e528);
    }
    float _e536 = v_7.mask.x;
    float4 _e537 = color_1;
    float _e540 = color_1.w;
    float _e543 = color_1.w;
    float3 _e545 = rgb;
    float _e546 = scale;
    float _e549 = color_1.w;
    bool _e551 = premultiplied_1;
    const float4 _e553 = tinted(_e536, (_e551 ? float4((_e545 * _e546), _e549) : float4((_e537.xyz * _e540), _e543)));
    return _e553;
}

float4 shade(Out input_2)
{
    const float4 _e4 = shade_texel(input_2, (0.0).xxxx, false);
    return _e4;
}

float4 basic(Basic v_8)
{
    if ((v_8.texture_ > 0.5)) {
        float4 tex_2 = atlas.Sample(tex_sampler, v_8.uv);
        const float _e12 = firm(tex_2.w, v_8.firmness);
        float a_3 = (v_8.color.w * _e12);
        return float4(((v_8.color.xyz * tex_2.xyz) * ((v_8.texture_ > 1.5) ? v_8.color.w : a_3)), a_3);
    }
    return float4((v_8.color.xyz * v_8.color.w), v_8.color.w);
}

uint2 glyph(uint i_2)
{
    switch(i_2) {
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

float4 characters(Out v_9)
{
    float shown = 1.0;
    float glyph_alpha = 1.0;
    bool scrambling = false;
    uint scramble = 0u;
    uint index_2 = (uint)0;
    float lit_ = 0.0;
    bool local_10 = (bool)0;

    float _e7 = viewport.z;
    float size_2 = ((v_9.options.y - 2.0) * _e7);
    float3 reveal = v_9.color.xyz;
    float2 cell_size = (float2(6.0, 8.0) * size_2);
    float2 cell = floor((v_9.position.xy / cell_size));
    float2 to_centre = (((cell + (0.5).xx) * cell_size) - v_9.position.xy);
    float2 _e30 = ddx_fine(v_9.uv);
    float2 _e35 = ddy_fine(v_9.uv);
    float4 at_2 = atlas.SampleLevel(tex_sampler, ((v_9.uv + (_e30 * to_centre.x)) + (_e35 * to_centre.y)), 0.0);
    float4 own = atlas.Sample(tex_sampler, v_9.uv);
    uint2 c_2 = uint2(naga_f2i32(cell));
    if ((reveal.y > 0.0)) {
        float _e62 = viewport.z;
        float4 _e66 = viewport;
        float2 q_2 = (abs(((((v_9.position.xy / (_e62).xx) / _e66.xy) - (0.5).xx) - v_9.border.zw)) * 2.0);
        float2 q4_ = (((q_2 * q_2) * q_2) * q_2);
        shown = smoothstep((reveal.y * 0.35), (reveal.y * 1.35), (reveal.x - sqrt(sqrt((q4_.x + q4_.y)))));
        float _e101 = viewport.z;
        float4 _e105 = viewport;
        float2 qc = (abs(((((((cell + (0.5).xx) * cell_size) / (_e101).xx) / _e105.xy) - (0.5).xx) - v_9.border.zw)) * 2.0);
        float2 qc4_ = (((qc * qc) * qc) * qc);
        const float _e127 = cell_hash(c_2);
        float front = ((reveal.x - sqrt(sqrt((qc4_.x + qc4_.y)))) + ((_e127 - 0.5) * reveal.z));
        float into_1 = (front / reveal.y);
        const float _e142 = cell_hash((c_2 + uint2(77u, 13u)));
        glyph_alpha = ((_e142 < pow(clamp(into_1, 0.0, 1.0), 0.7)) ? smoothstep(0.0, 0.6, into_1) : 0.0);
        scrambling = (into_1 < 1.0);
        scramble = naga_f2u32((max(into_1, 0.0) * 12.0));
    }
    float3 straight = ((at_2.w > 0.0) ? (at_2.xyz / (at_2.w).xxx) : (0.0).xxx);
    index_2 = naga_f2u32((pow(clamp((((dot(straight, float3(0.299, 0.587, 0.114)) * at_2.w) - 0.3) / 0.65), 0.0, 1.0), 1.6) * 10.999));
    bool _e188 = scrambling;
    if (_e188) {
        uint _e190 = scramble;
        uint _e195 = scramble;
        const float _e198 = cell_hash((c_2 + uint2(((_e190 * 7u) + 1u), _e195)));
        index_2 = (1u + naga_f2u32((_e198 * 9.999)));
    }
    uint _e203 = index_2;
    const uint2 _e204 = glyph(_e203);
    uint2 fp = naga_f2u32(floor(((v_9.position.xy - (cell * cell_size)) / (size_2).xx)));
    if ((fp.x < 5u)) {
        local_10 = (fp.y < 7u);
    } else {
        local_10 = false;
    }
    bool _e224 = local_10;
    if (_e224) {
        lit_ = float(((((fp.y < 6u) ? (_e204.x >> (fp.y * 5u)) : _e204.y) >> (4u - fp.x)) & 1u));
    }
    float3 ink = (straight / (max(max(straight.x, max(straight.y, straight.z)), 0.25)).xxx);
    float _e251 = lit_;
    float _e252 = glyph_alpha;
    float _e254 = shown;
    float k_4 = ((_e251 * _e252) * lerp(1.0, 0.65, _e254));
    float _e265 = shown;
    float _e274 = shown;
    return float4((((ink * at_2.w) * k_4) + (((own.xyz * 0.88) * _e265) * (1.0 - k_4))), ((at_2.w * k_4) + ((own.w * _e274) * (1.0 - k_4))));
}

float4 dithered(Out v_10)
{
    float _e7 = viewport.z;
    float dot_ = ((v_10.options.y - 2.0) * _e7);
    if ((dot_ <= 0.5)) {
        float4 _e14 = atlas.Sample(tex_sampler, v_10.uv);
        return _e14;
    }
    float2 cell_1 = floor((v_10.position.xy / (dot_).xx));
    float2 centre = (((cell_1 + (0.5).xx) * dot_) - v_10.position.xy);
    float2 _e31 = ddx_fine(v_10.uv);
    float2 _e36 = ddy_fine(v_10.uv);
    float4 tex_3 = atlas.SampleLevel(tex_sampler, ((v_10.uv + (_e31 * centre.x)) + (_e36 * centre.y)), 0.0);
    if ((tex_3.w <= 0.0)) {
        return tex_3;
    }
    uint2 c_3 = (uint2(naga_f2i32(cell_1)) & (3u).xx);
    uint a_4 = (c_3.x ^ c_3.y);
    uint b_3 = c_3.y;
    float bayer = float((((((a_4 & 1u) << 3u) | ((b_3 & 1u) << 2u)) | (a_4 & 2u)) | ((b_3 & 2u) >> 1u)));
    float3 straight_1 = (tex_3.xyz / (tex_3.w).xxx);
    float peak = max(straight_1.x, max(straight_1.y, straight_1.z));
    return float4((((peak > ((bayer + 0.5) / 16.0)) ? (straight_1 / (max(peak, 1e-5)).xxx) : (straight_1 * 0.08)) * tex_3.w), tex_3.w);
}

VertexOutput_vs vs(Vertex v, uint i : SV_VertexID)
{
    float2 position = (float2)0;
    float w = 1.0;
    Out o = (Out)0;

    float2 corner_1 = float2(float((i & 1u)), float((i >> 1u)));
    float2 p_4 = (v.rect.xy + (corner_1 * v.rect.zw));
    position = p_4;
    if ((v.options.z > 0.5)) {
        position = float2((dot(v.shape.xy, p_4) + v.border.x), (dot(v.shape.zw, p_4) + v.border.y));
    }
    if ((v.options.z > 1.5)) {
        w = max((dot(v.border.zw, p_4) + 1.0), 0.0001);
    }
    float _e49 = position.x;
    float _e52 = viewport.x;
    float _e56 = w;
    float _e58 = w;
    float _e60 = position.y;
    float _e63 = viewport.y;
    float _e68 = w;
    o.position = float4((((_e49 / _e52) * 2.0) - _e56), (_e58 - ((_e60 / _e63) * 2.0)), 0.0, _e68);
    o.uv = (v.uv.xy + (corner_1 * v.uv.zw));
    o.color = v.color;
    o.point_ = p_4;
    o.fade = v.fade;
    o.options = v.options;
    o.shape = v.shape;
    o.border = v.border;
    o.mask = v.mask;
    Out _e91 = o;
    const Out out_ = _e91;
    const VertexOutput_vs out_1 = { out_.uv, out_.color, out_.point_, out_.fade, out_.options, out_.shape, out_.border, out_.mask, out_.position };
    return out_1;
}

float4 fs(FragmentInput_fs fragmentinput_fs) : SV_Target0
{
    Out v_1 = { fragmentinput_fs.position_3, fragmentinput_fs.uv_2, fragmentinput_fs.color_3, fragmentinput_fs.point_1, fragmentinput_fs.fade_1, fragmentinput_fs.options_2, fragmentinput_fs.shape_1, fragmentinput_fs.border_1, fragmentinput_fs.mask_1 };
    const float4 _e1 = shade(v_1);
    return _e1;
}

Both ConstructBoth(float4 arg0, float4 arg1) {
    Both ret = (Both)0;
    ret.retained = arg0;
    ret.drawable = arg1;
    return ret;
}

Both fs_both(FragmentInput_fs_both fragmentinput_fs_both)
{
    Out v_2 = { fragmentinput_fs_both.position_4, fragmentinput_fs_both.uv_3, fragmentinput_fs_both.color_4, fragmentinput_fs_both.point_2, fragmentinput_fs_both.fade_2, fragmentinput_fs_both.options_3, fragmentinput_fs_both.shape_2, fragmentinput_fs_both.border_2, fragmentinput_fs_both.mask_2 };
    const float4 _e1 = shade(v_2);
    const Both both = ConstructBoth(_e1, _e1);
    return both;
}

VertexOutput_vs_basic vs_basic(float4 rect : LOC0, float4 uv : LOC1, float4 color : LOC2, float4 options : LOC4, uint i_1 : SV_VertexID)
{
    Basic o_1 = (Basic)0;

    float2 corner_2 = float2(float((i_1 & 1u)), float((i_1 >> 1u)));
    float2 p_5 = (rect.xy + (corner_2 * rect.zw));
    float _e21 = viewport.x;
    float _e30 = viewport.y;
    o_1.position = float4((((p_5.x / _e21) * 2.0) - 1.0), (1.0 - ((p_5.y / _e30) * 2.0)), 0.0, 1.0);
    o_1.uv = (uv.xy + (corner_2 * uv.zw));
    o_1.color = color;
    o_1.texture_ = options.y;
    const float _e50 = firmness(options.y, color.xyz);
    o_1.firmness = _e50;
    Basic _e51 = o_1;
    const Basic basic_1 = _e51;
    const VertexOutput_vs_basic basic_1_ = { basic_1.uv, basic_1.color, basic_1.texture_, basic_1.firmness, basic_1.position };
    return basic_1_;
}

float4 fs_basic(FragmentInput_fs_basic fragmentinput_fs_basic) : SV_Target0
{
    Basic v_3 = { fragmentinput_fs_basic.position_6, fragmentinput_fs_basic.uv_5, fragmentinput_fs_basic.color_6, fragmentinput_fs_basic.texture_1, fragmentinput_fs_basic.firmness_2 };
    const float4 _e1 = basic(v_3);
    return _e1;
}

Both fs_basic_both(FragmentInput_fs_basic_both fragmentinput_fs_basic_both)
{
    Basic v_4 = { fragmentinput_fs_basic_both.position_7, fragmentinput_fs_basic_both.uv_6, fragmentinput_fs_basic_both.color_7, fragmentinput_fs_basic_both.texture_2, fragmentinput_fs_basic_both.firmness_3 };
    const float4 _e1 = basic(v_4);
    const Both both_1 = ConstructBoth(_e1, _e1);
    return both_1;
}

float4 zgx_image_effect(FragmentInput_zgx_image_effect fragmentinput_zgx_image_effect) : SV_Target0
{
    Out input = { fragmentinput_zgx_image_effect.position_8, fragmentinput_zgx_image_effect.uv_7, fragmentinput_zgx_image_effect.color_8, fragmentinput_zgx_image_effect.point_3, fragmentinput_zgx_image_effect.fade_3, fragmentinput_zgx_image_effect.options_4, fragmentinput_zgx_image_effect.shape_3, fragmentinput_zgx_image_effect.border_3, fragmentinput_zgx_image_effect.mask_3 };
    Out v_5 = (Out)0;
    float4 tex = (float4)0;

    if ((input.options.y <= 2.0)) {
        const float4 _e5 = shade(input);
        return _e5;
    }
    v_5 = input;
    float _e10 = v_5.options.w;
    if ((_e10 < -0.5)) {
        Out _e13 = v_5;
        const float4 _e14 = characters(_e13);
        tex = _e14;
        float _e18 = v_5.color.w;
        v_5.color = float4(1.0, 1.0, 1.0, _e18);
    } else {
        Out _e23 = v_5;
        const float4 _e24 = dithered(_e23);
        tex = _e24;
    }
    Out _e25 = v_5;
    float4 _e26 = tex;
    const float4 _e28 = shade_texel(_e25, _e26, true);
    return _e28;
}
