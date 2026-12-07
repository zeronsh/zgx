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
ByteAddressBuffer points : register(t2);

struct VertexOutput_vs {
    float2 uv_1 : LOC0;
    nointerpolation float4 color_4 : LOC1;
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
    nointerpolation float4 color_5 : LOC1;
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
    nointerpolation float4 color_6 : LOC1;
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
    nointerpolation float4 color_7 : LOC1;
    nointerpolation float texture_ : LOC2;
    nointerpolation float firmness_1 : LOC3;
    float4 position_5 : SV_Position;
};

struct FragmentInput_fs_basic {
    float2 uv_5 : LOC0;
    nointerpolation float4 color_8 : LOC1;
    nointerpolation float texture_1 : LOC2;
    nointerpolation float firmness_2 : LOC3;
    float4 position_6 : SV_Position;
};

struct FragmentInput_fs_basic_both {
    float2 uv_6 : LOC0;
    nointerpolation float4 color_9 : LOC1;
    nointerpolation float texture_2 : LOC2;
    nointerpolation float firmness_3 : LOC3;
    float4 position_7 : SV_Position;
};

struct FragmentInput_fs_polyline {
    float2 uv_7 : LOC0;
    nointerpolation float4 color_10 : LOC1;
    float2 point_3 : LOC2;
    nointerpolation float4 fade_3 : LOC3;
    nointerpolation float4 options_4 : LOC4;
    nointerpolation float4 shape_3 : LOC5;
    nointerpolation float4 border_3 : LOC6;
    nointerpolation float4 mask_3 : LOC7;
    float4 position_8 : SV_Position;
};

struct FragmentInput_fs_polyline_both {
    float2 uv_8 : LOC0;
    nointerpolation float4 color_11 : LOC1;
    float2 point_4 : LOC2;
    nointerpolation float4 fade_4 : LOC3;
    nointerpolation float4 options_5 : LOC4;
    nointerpolation float4 shape_4 : LOC5;
    nointerpolation float4 border_4 : LOC6;
    nointerpolation float4 mask_4 : LOC7;
    float4 position_9 : SV_Position;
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
    float2 d_4 = ((abs(q) - half_) + (radius_1).xx);
    float sdf = ((length(max(d_4, (0.0).xx)) + min(max(d_4.x, d_4.y), 0.0)) - radius_1);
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
    float4 c = float4((premultiplied.xyz / (premultiplied.w).xxx), 1.0);
    float3 rgb_1 = clamp(float3(dot(g.color0_, c), dot(g.color1_, c), dot(g.color2_, c)), (0.0).xxx, (1.0).xxx);
    return float4((rgb_1 * premultiplied.w), premultiplied.w);
}

float faded(float4 b_1, float4 f, float2 p_1)
{
    float4 t_1 = clamp((float4((p_1.y - b_1.y), (b_1.z - p_1.x), (b_1.w - p_1.y), (p_1.x - b_1.x)) / f), (0.0).xxxx, (1.0).xxxx);
    float4 k_4 = ((f > (0.0).xxxx) ? ((t_1 * t_1) * ((3.0).xxxx - (2.0 * t_1))) : (1.0).xxxx);
    return (((k_4.x * k_4.y) * k_4.z) * k_4.w);
}

float region(float index_1, float2 position_1)
{
    float k_1 = (float)0;

    Region g_1 = ConstructRegion(asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+0)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+16)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+32)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+48)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+64)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+80)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+96)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+112)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+128)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+144)));
    float _e10 = viewport.z;
    float2 p_6 = (position_1 / (_e10).xx);
    const float _e17 = rounded(g_1.round0_, g_1.radii0_, g_1.tint.y, p_6);
    const float _e22 = rounded(g_1.round1_, g_1.radii1_, g_1.tint.z, p_6);
    k_1 = (_e17 * _e22);
    float _e25 = k_1;
    const float _e28 = faded(g_1.fade_box, g_1.fade, p_6);
    k_1 = (_e25 * _e28);
    if ((g_1.tint.w > 0.5)) {
        Region o_2 = ConstructRegion(asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+0)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+16)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+32)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+48)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+64)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+80)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+96)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+112)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+128)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+144)));
        float _e42 = k_1;
        const float _e45 = faded(o_2.fade_box, o_2.fade, p_6);
        k_1 = (_e42 * _e45);
    }
    float _e47 = k_1;
    return _e47;
}

float2 shadow_erf(float2 x)
{
    float2 z = abs(x);
    float2 d_5 = ((1.0).xx + (z * ((0.07052308).xx + (z * ((0.04228201).xx + (z * ((0.009270527).xx + (z * ((0.0001520143).xx + (z * ((0.0002765672).xx + (z * 4.30638e-5))))))))))));
    float2 d2_ = (d_5 * d_5);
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
    float2 p_7 = ((at - middle) / (_e23).xx);
    float2 half_1 = (box.zw * 0.5);
    float4 into = float4((p_7.x + half_1.x), (half_1.x - p_7.x), (p_7.y + half_1.y), (half_1.y - p_7.y));
    float2 near = min(into.xz, into.yw);
    float2 far = max(into.xz, into.yw);
    float a_2 = (0.70710677 / sigma_1);
    float4 r_1 = min(radii, (min(half_1.x, half_1.y)).xxxx);
    float reach = (max(max(r_1.x, r_1.y), max(r_1.z, r_1.w)) + (3.0 * sigma_1));
    float lo_1 = min(near.x, near.y);
    if ((min(min(far.x, far.y), max(near.x, near.y)) >= max(reach, (4.1 * sigma_1)))) {
        const float2 _e81 = shadow_erf(((lo_1 * a_2)).xx);
        return (0.5 + (0.5 * _e81.x));
    }
    const float2 _e88 = shadow_erf((near * a_2));
    if (((min(far.x, far.y) * a_2) < 2.9)) {
        const float2 _e99 = shadow_erf((far * a_2));
        ef = _e99;
    }
    float _e102 = ef.x;
    float _e108 = ef.y;
    cover = ((0.25 * (_e88.x + _e102)) * (_e88.y + _e108));
    uint k_5 = (naga_f2u32(tile) - 1u);
    float side_1 = (float((((k_5 >> 20u) & 3u) + 1u)) * 32.0);
    float2 origin_1 = (float2(float(((k_5 >> 10u) & 1023u)), float((k_5 & 1023u))) * 2.0);
    float apart = (((k_5 & 4194304u) != 0u) ? 0.0 : side_1);
    float2 size_1 = float2(NagaDimensions2D(atlas));
    if ((far.x >= reach)) {
        local_3 = (far.y >= reach);
    } else {
        local_3 = false;
    }
    bool _e151 = local_3;
    if (_e151) {
        bool right = (p_7.x > 0.0);
        bool bottom = (p_7.y > 0.0);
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

float shadow_outside(Out v_7)
{
    float spread = v_7.mask.y;
    float4 box_3 = float4(((v_7.fade.xy - v_7.uv) + (spread).xx), (v_7.fade.zw - ((2.0 * spread)).xx));
    float4 radii_1 = ((v_7.border > (0.0).xxxx) ? (v_7.border - (spread).xxxx) : (v_7.shape.x).xxxx);
    const float _e29 = rounded(box_3, radii_1, 0.0, v_7.point_);
    return (1.0 - _e29);
}

float2 centred(float2 at_1, float4 box_1)
{
    float _e9 = viewport.z;
    float2 middle_1 = (round((((box_1.xy + (box_1.zw * 0.5)) * _e9) * 64.0)) / (64.0).xx);
    float _e21 = viewport.z;
    return (abs((at_1 - middle_1)) / (_e21).xx);
}

float4 shade_texel(Out input, float4 given, bool has_texel)
{
    Out v_8 = (Out)0;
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
    float4 tex = (float4)0;

    v_8 = input;
    float _e6 = v_8.options.z;
    if ((_e6 < 0.5)) {
        float4 _e11 = v_8.position;
        float _e15 = viewport.z;
        v_8.point_ = (_e11.xy / (_e15).xx);
    }
    float4 _e19 = v_8.color;
    color_1 = _e19;
    float _e23 = v_8.options.z;
    if ((_e23 < 0.5)) {
        float _e30 = v_8.shape.z;
        local_4 = (_e30 > 0.0);
    } else {
        local_4 = false;
    }
    bool _e34 = local_4;
    if (_e34) {
        float _e39 = v_8.shape.y;
        local_5 = (_e39 > 0.5);
    } else {
        local_5 = false;
    }
    bool _e43 = local_5;
    if (_e43) {
        float _e48 = v_8.shape.w;
        local_6 = (_e48 < 1.5);
    } else {
        local_6 = false;
    }
    bool _e52 = local_6;
    if (_e52) {
        float _e54 = color_1.w;
        Out _e55 = v_8;
        const float _e56 = shadow_outside(_e55);
        float4 _e58 = v_8.position;
        float4 _e61 = v_8.fade;
        float4 _e63 = v_8.border;
        float _e66 = v_8.shape.z;
        float _e69 = v_8.shape.y;
        const float _e70 = shadow_tiled(_e58.xy, _e61, _e63, _e66, _e69);
        color_1.w = (_e54 * (_e56 * _e70));
    } else {
        float _e75 = v_8.options.z;
        if ((_e75 < 0.5)) {
            float _e82 = v_8.shape.w;
            if (!((_e82 > 0.5))) {
                float _e90 = v_8.shape.z;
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
            float _e99 = v_8.point_.x;
            float _e102 = v_8.fade.x;
            float _e105 = v_8.fade.z;
            bool right_1 = (_e99 > (_e102 + (_e105 * 0.5)));
            float _e112 = v_8.point_.y;
            float _e115 = v_8.fade.y;
            float _e118 = v_8.fade.w;
            bool bottom_1 = (_e112 > (_e115 + (_e118 * 0.5)));
            float _e125 = v_8.shape.x;
            corner = _e125;
            float _e129 = v_8.options.w;
            if ((_e129 > 0.5)) {
                float _e134 = v_8.border.x;
                float _e137 = v_8.border.y;
                float _e141 = v_8.border.w;
                float _e144 = v_8.border.z;
                corner = (bottom_1 ? (right_1 ? _e144 : _e141) : (right_1 ? _e137 : _e134));
            }
            float _e147 = corner;
            float _e150 = v_8.fade.z;
            float _e153 = v_8.fade.w;
            float radius_3 = clamp(_e147, 0.0, (min(_e150, _e153) * 0.5));
            float4 _e160 = v_8.position;
            float4 _e163 = v_8.fade;
            const float2 _e164 = centred(_e160.xy, _e163);
            float4 _e166 = v_8.fade;
            float2 q_1 = (_e164 - ((_e166.zw * 0.5) - (radius_3).xx));
            float2 outside = max(q_1, (0.0).xx);
            float reach_1 = length(outside);
            float distance_ = ((reach_1 + min(max(q_1.x, q_1.y), 0.0)) - radius_3);
            float2 gradient = ((reach_1 > 0.0) ? (outside / (max(reach_1, 1e-20)).xx) : ((q_1.x > q_1.y) ? float2(1.0, 0.0) : float2(0.0, 1.0)));
            float _e203 = viewport.z;
            float2 slope = (gradient / (_e203).xx);
            float _e208 = v_8.shape.y;
            if ((_e208 < 0.0)) {
                float _e213 = v_8.shape.x;
                uint a_3 = naga_f2u32(_e213);
                float _e217 = v_8.shape.z;
                uint b_3 = naga_f2u32(_e217);
                float4 sides = (float4(float((a_3 & 4095u)), float((a_3 >> 12u)), float((b_3 & 4095u)), float((b_3 >> 12u))) / (16.0).xxxx);
                float across = (right_1 ? sides.y : sides.w);
                float down = (bottom_1 ? sides.z : sides.x);
                float4 _e242 = v_8.fade;
                float4 _e247 = v_8.fade;
                float4 box_4 = float4((_e242.xy + sides.wx), max(((_e247.zw - sides.wx) - sides.yz), (0.0).xx));
                float inner_radius = clamp((radius_3 - ((across + down) * 0.5)), 0.0, (min(box_4.z, box_4.w) * 0.5));
                float4 _e269 = v_8.position;
                const float2 _e271 = centred(_e269.xy, box_4);
                float2 iq = (_e271 - ((box_4.zw * 0.5) - (inner_radius).xx));
                float inside = ((length(max(iq, (0.0).xx)) + min(max(iq.x, iq.y), 0.0)) - inner_radius);
                float aa = max((slope.x + slope.y), 0.5);
                if ((box_4.z > 0.0)) {
                    local_9 = (box_4.w > 0.0);
                } else {
                    local_9 = false;
                }
                bool _e309 = local_9;
                float hollow = (_e309 ? clamp((0.5 - (inside / aa)), 0.0, 1.0) : 0.0);
                float _e313 = color_1.w;
                color_1.w = (_e313 * max((clamp((0.5 - (distance_ / aa)), 0.0, 1.0) - hollow), 0.0));
            } else {
                float _e326 = v_8.shape.z;
                if ((_e326 > 0.0)) {
                    float _e331 = v_8.shape.w;
                    if ((_e331 < 1.5)) {
                        float _e335 = color_1.w;
                        Out _e336 = v_8;
                        const float _e337 = shadow_outside(_e336);
                        color_1.w = (_e335 * _e337);
                    }
                    float _e341 = v_8.shape.z;
                    float x_2 = (distance_ / (_e341 * 1.4142135));
                    float x2_ = (x_2 * x_2);
                    float e_1 = (sign(x_2) * sqrt((1.0 - exp(((-(x2_) * (1.2732395 + (0.147 * x2_))) / (1.0 + (0.147 * x2_)))))));
                    float _e364 = color_1.w;
                    color_1.w = (_e364 * (0.5 - (0.5 * e_1)));
                } else {
                    float dx = slope.x;
                    float dy = slope.y;
                    float aa_1 = max(((radius_3 <= 0.0) ? max(dx, dy) : (dx + dy)), 0.5);
                    float outer = clamp((0.5 - (distance_ / aa_1)), 0.0, 1.0);
                    float _e387 = v_8.shape.y;
                    float inner = clamp((0.5 - ((distance_ + _e387) / aa_1)), 0.0, 1.0);
                    float _e397 = v_8.border.w;
                    float ba = (_e397 * (outer - inner));
                    float _e401 = color_1.w;
                    float fa = (_e401 * (outer - ba));
                    float alpha = (ba + fa);
                    float4 _e406 = v_8.border;
                    float4 _e409 = color_1;
                    float3 rgb_2 = ((alpha > 0.0) ? (((_e406.xyz * ba) + (_e409.xyz * fa)) / (max(alpha, 1e-5)).xxx) : (0.0).xxx);
                    color_1 = float4(rgb_2, alpha);
                }
            }
        }
    }
    float _e432 = v_8.options.y;
    if ((_e432 > 0.5)) {
        tex = given;
        if (!(has_texel)) {
            float2 _e440 = v_8.uv;
            float4 _e441 = atlas.Sample(tex_sampler, _e440);
            tex = _e441;
        }
        float _e444 = v_8.options.y;
        if ((_e444 > 1.5)) {
            premultiplied_1 = true;
            float4 _e448 = color_1;
            float4 _e450 = tex;
            float _e454 = color_1.w;
            rgb = ((_e448.xyz * _e450.xyz) * _e454);
            float _e458 = color_1.w;
            float _e460 = tex.w;
            color_1.w = (_e458 * _e460);
        } else {
            float4 _e462 = color_1;
            float4 _e464 = tex;
            float _e468 = color_1.w;
            float _e470 = tex.w;
            float _e473 = v_8.options.y;
            float4 _e474 = color_1;
            const float _e476 = firmness(_e473, _e474.xyz);
            const float _e477 = firm(_e470, _e476);
            color_1 = float4((_e462.xyz * _e464.xyz), (_e468 * _e477));
        }
    }
    float _e482 = v_8.options.x;
    if ((_e482 > 0.0)) {
        float2 _e486 = v_8.point_;
        float4 _e488 = v_8.fade;
        float4 _e492 = v_8.fade;
        float4 _e495 = v_8.fade;
        float2 _e499 = v_8.point_;
        float2 distance_1 = min((_e486 - _e488.xy), ((_e492.xy + _e495.zw) - _e499));
        float _e507 = v_8.options.x;
        float f_1 = clamp((min(distance_1.x, distance_1.y) / _e507), 0.0, 1.0);
        float _e513 = color_1.w;
        color_1.w = (_e513 * f_1);
        float _e515 = scale;
        scale = (_e515 * f_1);
    }
    float _e519 = v_8.mask.x;
    if ((_e519 > 0.5)) {
        float _e524 = v_8.mask.x;
        float4 _e526 = v_8.position;
        const float _e528 = region(_e524, _e526.xy);
        float _e530 = color_1.w;
        color_1.w = (_e530 * _e528);
        float _e532 = scale;
        scale = (_e532 * _e528);
    }
    float _e536 = v_8.mask.x;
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

float4 shade(Out input_1)
{
    const float4 _e4 = shade_texel(input_1, (0.0).xxxx, false);
    return _e4;
}

float4 basic(Basic v_9)
{
    if ((v_9.texture_ > 0.5)) {
        float4 tex_1 = atlas.Sample(tex_sampler, v_9.uv);
        const float _e12 = firm(tex_1.w, v_9.firmness);
        float a_4 = (v_9.color.w * _e12);
        return float4(((v_9.color.xyz * tex_1.xyz) * ((v_9.texture_ > 1.5) ? v_9.color.w : a_4)), a_4);
    }
    return float4((v_9.color.xyz * v_9.color.w), v_9.color.w);
}

float zgx_distance(float2 p_2, float2 a_1, float2 b_2)
{
    float2 pa = (p_2 - a_1);
    float2 ba_1 = (b_2 - a_1);
    return length((pa - (ba_1 * clamp((dot(pa, ba_1) / max(dot(ba_1, ba_1), 1e-12)), 0.0, 1.0))));
}

float zgx_join(float d_1, float2 p_3, float2 v_10, float2 d0_, float2 d1_, float h, float join, float limit)
{
    bool local_10 = (bool)0;
    bool local_11 = (bool)0;
    bool local_12 = (bool)0;
    bool local_13 = (bool)0;

    float turn = ((d0_.x * d1_.y) - (d0_.y * d1_.x));
    if (!((join > 1.5))) {
        local_10 = (abs(turn) < 1e-6);
    } else {
        local_10 = true;
    }
    bool _e24 = local_10;
    if (_e24) {
        return d_1;
    }
    float side_2 = ((turn > 0.0) ? -1.0 : 1.0);
    float2 n0_ = (float2(-(d0_.y), d0_.x) * side_2);
    float2 n1_ = (float2(-(d1_.y), d1_.x) * side_2);
    float2 m = normalize((n0_ + n1_));
    float cos_half = sqrt(max(((1.0 + dot(n0_, n1_)) * 0.5), 0.0));
    float2 q_2 = (p_3 - v_10);
    if ((join < 0.5)) {
        local_11 = (cos_half > 1e-6);
    } else {
        local_11 = false;
    }
    bool _e58 = local_11;
    if (_e58) {
        local_12 = ((1.0 / cos_half) <= limit);
    } else {
        local_12 = false;
    }
    bool _e65 = local_12;
    if (_e65) {
        float2 a_5 = (v_10 + (n0_ * h));
        float2 b_4 = (v_10 + (n1_ * h));
        float2 tip = (v_10 + (m * (h / cos_half)));
        float inside_1 = max(max((dot(q_2, n0_) - h), (dot(q_2, n1_) - h)), max(-(dot(q_2, d0_)), dot(q_2, d1_)));
        const float _e83 = zgx_distance(p_3, a_5, tip);
        const float _e84 = zgx_distance(p_3, tip, b_4);
        float kite = ((inside_1 <= 0.0) ? inside_1 : min(_e83, _e84));
        return min(d_1, kite);
    }
    if (!((dot(q_2, d0_) < 0.0))) {
        local_13 = (dot(q_2, d1_) > 0.0);
    } else {
        local_13 = true;
    }
    bool _e100 = local_13;
    if (_e100) {
        return d_1;
    }
    return max(d_1, min((dot(q_2, m) - (h * cos_half)), ((h + 1.0) - length(q_2))));
}

float zgx_cap(float d_2, float2 p_4, float2 e, float2 out_, float h_1, float cap)
{
    float2 q_3 = (p_4 - e);
    float along = dot(q_3, out_);
    if ((cap < 0.5)) {
        return max(d_2, min(along, ((h_1 + 1.0) - length(q_3))));
    }
    if ((cap > 1.5)) {
        return d_2;
    }
    float2 box_5 = (abs(float2((along - (h_1 * 0.5)), dot(q_3, float2(-(out_.y), out_.x)))) - float2((h_1 * 0.5), h_1));
    return min(d_2, (length(max(box_5, (0.0).xx)) + min(max(box_5.x, box_5.y), 0.0)));
}

uint naga_div(uint lhs, uint rhs) {
    return lhs / (rhs == 0u ? 1u : rhs);
}

uint zgx_seek(uint first, uint count, float x_1)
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
        if ((_e18 < x_1)) {
            lo = (mid + 1u);
        } else {
            hi = mid;
        }
    }
    uint _e22 = lo;
    return _e22;
}

float zgx_round_box(float2 p_5, float4 box_2, float4 corners)
{
    float2 q0_ = (p_5 - (box_2.xy + (box_2.zw * 0.5)));
    float r_2 = ((q0_.y < 0.0) ? ((q0_.x > 0.0) ? corners.y : corners.x) : ((q0_.x > 0.0) ? corners.z : corners.w));
    float2 q_4 = ((abs(q0_) - (box_2.zw * 0.5)) + (r_2).xx);
    return ((length(max(q_4, (0.0).xx)) + min(max(q_4.x, q_4.y), 0.0)) - r_2);
}

float4 zgx_inset(Out v_11)
{
    float4 color_2 = (float4)0;

    float _e5 = viewport.z;
    float2 p_8 = (v_11.position.xy / (_e5).xx);
    uint first_1 = (naga_f2u32(v_11.mask.y) - 1u);
    float2 offset = asfloat(points.Load2(first_1*8));
    float sigma_2 = asfloat(points.Load(0+(first_1 + 1u)*8));
    float spread_1 = asfloat(points.Load(4+(first_1 + 1u)*8));
    float4 hole = float4(((v_11.fade.xy + offset) + (spread_1).xx), max((v_11.fade.zw - ((spread_1 * 2.0)).xx), (0.0).xx));
    const float _e49 = zgx_round_box(p_8, hole, max((v_11.border - (spread_1).xxxx), (0.0).xxxx));
    float x_3 = (_e49 / (sigma_2 * 1.4142135));
    float x2_1 = (x_3 * x_3);
    float e_2 = (sign(x_3) * sqrt((1.0 - exp(((-(x2_1) * (1.2732395 + (0.147 * x2_1))) / (1.0 + (0.147 * x2_1)))))));
    float _e73 = viewport.z;
    float aa_2 = max((1.0 / _e73), 0.5);
    const float _e80 = zgx_round_box(p_8, v_11.fade, v_11.border);
    float cover_1 = clamp((0.5 - (_e80 / aa_2)), 0.0, 1.0);
    color_2 = ((float4((v_11.color.xyz * v_11.color.w), v_11.color.w) * (0.5 + (0.5 * e_2))) * cover_1);
    if ((v_11.mask.x > 0.5)) {
        float4 _e106 = color_2;
        const float _e111 = region(v_11.mask.x, v_11.position.xy);
        color_2 = (_e106 * _e111);
    }
    float4 _e115 = color_2;
    const float4 _e116 = tinted(v_11.mask.x, _e115);
    return _e116;
}

float4 zgx_polyline(Out input_2)
{
    float d_3 = 1000000000.0;
    uint k_2 = (uint)0;
    uint k_3 = (uint)0;
    float4 color_3 = (float4)0;

    if ((input_2.shape.x > 1.5)) {
        const float4 _e5 = zgx_inset(input_2);
        return _e5;
    }
    float _e10 = viewport.z;
    float2 p_9 = (input_2.position.xy / (_e10).xx);
    uint first_2 = (naga_f2u32(input_2.mask.y) - 1u);
    uint count_1 = naga_f2u32(input_2.mask.z);
    float h_2 = input_2.border.x;
    float cap_1 = input_2.border.y;
    float join_1 = input_2.border.z;
    float limit_1 = input_2.border.w;
    float reach_2 = ((h_2 * max(limit_1, 1.42)) + 1.0);
    const uint _e36 = zgx_seek(first_2, count_1, (p_9.x - reach_2));
    uint lo_2 = ((_e36 == 0u) ? 0u : (_e36 - 1u));
    const uint _e47 = zgx_seek(first_2, count_1, ((p_9.x + reach_2) + 0.001));
    uint hi_1 = min(min(_e47, (count_1 - 1u)), (lo_2 + 32u));
    k_2 = lo_2;
    uint2 loop_bound_1 = uint2(4294967295u, 4294967295u);
    bool loop_init = true;
    while(true) {
        if (all(loop_bound_1 == uint2(0u, 0u))) { break; }
        loop_bound_1 -= uint2(loop_bound_1.y == 0u, 1u);
        if (!loop_init) {
            uint _e75 = k_2;
            k_2 = (_e75 + 1u);
        }
        loop_init = false;
        uint _e57 = k_2;
        if ((_e57 < hi_1)) {
        } else {
            break;
        }
        {
            float _e59 = d_3;
            uint _e61 = k_2;
            float2 _e64 = asfloat(points.Load2((first_2 + _e61)*8));
            uint _e66 = k_2;
            float2 _e71 = asfloat(points.Load2(((first_2 + _e66) + 1u)*8));
            const float _e72 = zgx_distance(p_9, _e64, _e71);
            d_3 = min(_e59, _e72);
        }
    }
    float _e77 = d_3;
    d_3 = (_e77 - h_2);
    if ((join_1 < 1.5)) {
        k_3 = max(lo_2, 1u);
        uint2 loop_bound_2 = uint2(4294967295u, 4294967295u);
        bool loop_init_1 = true;
        while(true) {
            if (all(loop_bound_2 == uint2(0u, 0u))) { break; }
            loop_bound_2 -= uint2(loop_bound_2.y == 0u, 1u);
            if (!loop_init_1) {
                uint _e112 = k_3;
                k_3 = (_e112 + 1u);
            }
            loop_init_1 = false;
            uint _e84 = k_3;
            if ((_e84 < hi_1)) {
            } else {
                break;
            }
            {
                uint _e87 = k_3;
                float2 a_6 = asfloat(points.Load2(((first_2 + _e87) - 1u)*8));
                uint _e94 = k_3;
                float2 b_5 = asfloat(points.Load2((first_2 + _e94)*8));
                uint _e99 = k_3;
                float2 c_1 = asfloat(points.Load2(((first_2 + _e99) + 1u)*8));
                float _e105 = d_3;
                const float _e110 = zgx_join(_e105, p_9, b_5, normalize((b_5 - a_6)), normalize((c_1 - b_5)), h_2, join_1, limit_1);
                d_3 = _e110;
            }
        }
    }
    if ((cap_1 < 1.5)) {
        if ((lo_2 == 0u)) {
            float _e118 = d_3;
            float2 _e121 = asfloat(points.Load2(first_2*8));
            float2 _e124 = asfloat(points.Load2(first_2*8));
            float2 _e129 = asfloat(points.Load2((first_2 + 1u)*8));
            const float _e132 = zgx_cap(_e118, p_9, _e121, normalize((_e124 - _e129)), h_2, cap_1);
            d_3 = _e132;
        }
        if ((hi_1 == (count_1 - 1u))) {
            float2 e_3 = asfloat(points.Load2(((first_2 + count_1) - 1u)*8));
            float _e142 = d_3;
            float2 _e148 = asfloat(points.Load2(((first_2 + count_1) - 2u)*8));
            const float _e151 = zgx_cap(_e142, p_9, e_3, normalize((e_3 - _e148)), h_2, cap_1);
            d_3 = _e151;
        }
    }
    float _e154 = viewport.z;
    float aa_3 = max((1.0 / _e154), 0.5);
    color_3 = input_2.color;
    float _e162 = color_3.w;
    float _e163 = d_3;
    color_3.w = (_e162 * clamp((0.5 - (_e163 / aa_3)), 0.0, 1.0));
    if ((input_2.mask.x > 0.5)) {
        float _e176 = color_3.w;
        const float _e181 = region(input_2.mask.x, input_2.position.xy);
        color_3.w = (_e176 * _e181);
    }
    float4 _e185 = color_3;
    float _e188 = color_3.w;
    float _e191 = color_3.w;
    const float4 _e193 = tinted(input_2.mask.x, float4((_e185.xyz * _e188), _e191));
    return _e193;
}

VertexOutput_vs vs(Vertex v, uint i : SV_VertexID)
{
    float2 position = (float2)0;
    float w = 1.0;
    Out o = (Out)0;

    float2 corner_1 = float2(float((i & 1u)), float((i >> 1u)));
    float2 p_10 = (v.rect.xy + (corner_1 * v.rect.zw));
    position = p_10;
    if ((v.options.z > 0.5)) {
        position = float2((dot(v.shape.xy, p_10) + v.border.x), (dot(v.shape.zw, p_10) + v.border.y));
    }
    if ((v.options.z > 1.5)) {
        w = max((dot(v.border.zw, p_10) + 1.0), 0.0001);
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
    o.point_ = p_10;
    o.fade = v.fade;
    o.options = v.options;
    o.shape = v.shape;
    o.border = v.border;
    o.mask = v.mask;
    Out _e91 = o;
    const Out out_1 = _e91;
    const VertexOutput_vs out_1_ = { out_1.uv, out_1.color, out_1.point_, out_1.fade, out_1.options, out_1.shape, out_1.border, out_1.mask, out_1.position };
    return out_1_;
}

float4 fs(FragmentInput_fs fragmentinput_fs) : SV_Target0
{
    Out v_1 = { fragmentinput_fs.position_3, fragmentinput_fs.uv_2, fragmentinput_fs.color_5, fragmentinput_fs.point_1, fragmentinput_fs.fade_1, fragmentinput_fs.options_2, fragmentinput_fs.shape_1, fragmentinput_fs.border_1, fragmentinput_fs.mask_1 };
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
    Out v_2 = { fragmentinput_fs_both.position_4, fragmentinput_fs_both.uv_3, fragmentinput_fs_both.color_6, fragmentinput_fs_both.point_2, fragmentinput_fs_both.fade_2, fragmentinput_fs_both.options_3, fragmentinput_fs_both.shape_2, fragmentinput_fs_both.border_2, fragmentinput_fs_both.mask_2 };
    const float4 _e1 = shade(v_2);
    const Both both = ConstructBoth(_e1, _e1);
    return both;
}

VertexOutput_vs_basic vs_basic(float4 rect : LOC0, float4 uv : LOC1, float4 color : LOC2, float4 options : LOC4, uint i_1 : SV_VertexID)
{
    Basic o_1 = (Basic)0;

    float2 corner_2 = float2(float((i_1 & 1u)), float((i_1 >> 1u)));
    float2 p_11 = (rect.xy + (corner_2 * rect.zw));
    float _e21 = viewport.x;
    float _e30 = viewport.y;
    o_1.position = float4((((p_11.x / _e21) * 2.0) - 1.0), (1.0 - ((p_11.y / _e30) * 2.0)), 0.0, 1.0);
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
    Basic v_3 = { fragmentinput_fs_basic.position_6, fragmentinput_fs_basic.uv_5, fragmentinput_fs_basic.color_8, fragmentinput_fs_basic.texture_1, fragmentinput_fs_basic.firmness_2 };
    const float4 _e1 = basic(v_3);
    return _e1;
}

Both fs_basic_both(FragmentInput_fs_basic_both fragmentinput_fs_basic_both)
{
    Basic v_4 = { fragmentinput_fs_basic_both.position_7, fragmentinput_fs_basic_both.uv_6, fragmentinput_fs_basic_both.color_9, fragmentinput_fs_basic_both.texture_2, fragmentinput_fs_basic_both.firmness_3 };
    const float4 _e1 = basic(v_4);
    const Both both_1 = ConstructBoth(_e1, _e1);
    return both_1;
}

float4 fs_polyline(FragmentInput_fs_polyline fragmentinput_fs_polyline) : SV_Target0
{
    Out v_5 = { fragmentinput_fs_polyline.position_8, fragmentinput_fs_polyline.uv_7, fragmentinput_fs_polyline.color_10, fragmentinput_fs_polyline.point_3, fragmentinput_fs_polyline.fade_3, fragmentinput_fs_polyline.options_4, fragmentinput_fs_polyline.shape_3, fragmentinput_fs_polyline.border_3, fragmentinput_fs_polyline.mask_3 };
    const float4 _e1 = zgx_polyline(v_5);
    return _e1;
}

Both fs_polyline_both(FragmentInput_fs_polyline_both fragmentinput_fs_polyline_both)
{
    Out v_6 = { fragmentinput_fs_polyline_both.position_9, fragmentinput_fs_polyline_both.uv_8, fragmentinput_fs_polyline_both.color_11, fragmentinput_fs_polyline_both.point_4, fragmentinput_fs_polyline_both.fade_4, fragmentinput_fs_polyline_both.options_5, fragmentinput_fs_polyline_both.shape_4, fragmentinput_fs_polyline_both.border_4, fragmentinput_fs_polyline_both.mask_4 };
    const float4 _e1 = zgx_polyline(v_6);
    const Both both_2 = ConstructBoth(_e1, _e1);
    return both_2;
}
