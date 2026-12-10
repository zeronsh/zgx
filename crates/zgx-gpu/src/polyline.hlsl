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
    float2 d_3 = ((abs(q) - half_) + (radius).xx);
    float sdf = ((length(max(d_3, ZeroValuefloat2())) + min(max(d_3.x, d_3.y), 0.0)) - radius);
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
    float4 k_4 = ((f > ZeroValuefloat4()) ? ((t_1 * t_1) * ((3.0).xxxx - (2.0 * t_1))) : (1.0).xxxx);
    return (((k_4.x * k_4.y) * k_4.z) * k_4.w);
}

float region(float index_1, float2 position_1)
{
    float k_1 = (float)0;

    Region g_1 = ConstructRegion(asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+0)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+16)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+32)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+48)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+64)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+80)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+96)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+112)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+128)), asfloat(regions.Load4((naga_f2u32(index_1) - 1u)*160+144)));
    float _e10 = viewport.z;
    float2 p_7 = (position_1 / (_e10).xx);
    const float _e17 = rounded(g_1.round0_, g_1.radii0_, g_1.tint.y, p_7);
    const float _e22 = rounded(g_1.round1_, g_1.radii1_, g_1.tint.z, p_7);
    k_1 = (_e17 * _e22);
    float _e25 = k_1;
    const float _e28 = faded(g_1.fade_box, g_1.fade, p_7);
    k_1 = (_e25 * _e28);
    if ((g_1.tint.w > 0.5)) {
        Region o_1 = ConstructRegion(asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+0)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+16)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+32)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+48)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+64)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+80)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+96)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+112)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+128)), asfloat(regions.Load4((naga_f2u32(g_1.tint.w) - 1u)*160+144)));
        float _e42 = k_1;
        const float _e45 = faded(o_1.fade_box, o_1.fade, p_7);
        k_1 = (_e42 * _e45);
    }
    float _e47 = k_1;
    return _e47;
}

float shadow_outside(Out v_7)
{
    float spread = v_7.mask.y;
    float4 box_2 = float4(((v_7.fade.xy - v_7.uv) + (spread).xx), (v_7.fade.zw - ((2.0 * spread)).xx));
    float4 radii = ((v_7.border > ZeroValuefloat4()) ? (v_7.border - (spread).xxxx) : (v_7.shape.x).xxxx);
    const float _e29 = rounded(box_2, radii, 0.0, v_7.point_);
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

float4 shade_texel(Out input, float4 given, bool has_texel)
{
    Out v_8 = (Out)0;
    float4 color_1 = (float4)0;
    bool local_3 = (bool)0;
    bool local_4 = (bool)0;
    float corner = (float)0;
    bool local_5 = (bool)0;
    bool local_6 = (bool)0;
    bool local_7 = (bool)0;
    bool premultiplied_1 = false;
    float3 rgb = ZeroValuefloat3();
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
        float _e30 = v_8.shape.w;
        if (!((_e30 > 0.5))) {
            float _e38 = v_8.shape.z;
            local_4 = (_e38 > 0.0);
        } else {
            local_4 = true;
        }
        bool _e42 = local_4;
        local_3 = _e42;
    } else {
        local_3 = false;
    }
    bool _e44 = local_3;
    if (_e44) {
        float4 _e46 = v_8.position;
        float4 _e49 = v_8.fade;
        const float2 _e50 = centred(_e46.xy, _e49);
        bool right = (_e50.x > 0.0);
        bool bottom = (_e50.y > 0.0);
        float _e59 = v_8.shape.x;
        corner = _e59;
        float _e63 = v_8.options.w;
        if ((_e63 > 0.5)) {
            float _e68 = v_8.border.x;
            float _e71 = v_8.border.y;
            float _e75 = v_8.border.w;
            float _e78 = v_8.border.z;
            corner = (bottom ? (right ? _e78 : _e75) : (right ? _e71 : _e68));
        }
        float _e81 = corner;
        float _e85 = v_8.fade.z;
        float _e88 = v_8.fade.w;
        float radius_1 = clamp(_e81, 0.0, (min(_e85, _e88) * 0.5));
        float4 _e95 = v_8.fade;
        float2 q_1 = (abs(_e50) - ((_e95.zw * 0.5) - (radius_1).xx));
        float _e104 = v_8.shape.y;
        if ((_e104 > 0.0)) {
            float _e111 = v_8.shape.z;
            local_5 = (_e111 > 0.0);
        } else {
            local_5 = false;
        }
        bool _e115 = local_5;
        if (_e115) {
            float _e120 = v_8.shape.w;
            local_6 = (_e120 < 1.5);
        } else {
            local_6 = false;
        }
        bool _e124 = local_6;
        if (_e124) {
            float _e126 = color_1.w;
            Out _e127 = v_8;
            const float _e128 = shadow_outside(_e127);
            float _e136 = v_8.shape.y;
            float _e143 = v_8.shape.z;
            float _e151 = v_8.shape.z;
            float _e159 = v_8.shape.y;
            float4 _e163 = v_8.options;
            float4 _e171 = atlas.SampleLevel(tex_sampler, ((((float2(float(right), float(bottom)) * (_e136 + 1.0)) + (saturate(((((radius_1 + (4.0 * _e143))).xx - q_1) / ((radius_1 + (8.0 * _e151))).xx)) * _e159)) - _e163.xy) / float2(NagaDimensions2D(atlas))), 0.0);
            color_1.w = (_e126 * (_e128 * dot(_e171.wy, float2(0.99610895, 0.0038910506))));
        } else {
            float2 outside = max(q_1, ZeroValuefloat2());
            float reach = length(outside);
            float distance_ = ((reach + min(max(q_1.x, q_1.y), 0.0)) - radius_1);
            float2 gradient = ((reach > 0.0) ? (outside / (max(reach, 1e-20)).xx) : ((q_1.x > q_1.y) ? float2(1.0, 0.0) : float2(0.0, 1.0)));
            float _e208 = viewport.z;
            float2 slope = (gradient / (_e208).xx);
            float _e213 = v_8.shape.y;
            if ((_e213 < 0.0)) {
                float _e218 = v_8.shape.x;
                uint a_2 = naga_f2u32(_e218);
                float _e222 = v_8.shape.z;
                uint b_3 = naga_f2u32(_e222);
                float4 sides = (float4(float((a_2 & 4095u)), float((a_2 >> 12u)), float((b_3 & 4095u)), float((b_3 >> 12u))) / (16.0).xxxx);
                float across = (right ? sides.y : sides.w);
                float down = (bottom ? sides.z : sides.x);
                float4 _e247 = v_8.fade;
                float4 _e252 = v_8.fade;
                float4 box_3 = float4((_e247.xy + sides.wx), max(((_e252.zw - sides.wx) - sides.yz), ZeroValuefloat2()));
                float inner_radius = clamp((radius_1 - ((across + down) * 0.5)), 0.0, (min(box_3.z, box_3.w) * 0.5));
                float4 _e273 = v_8.position;
                const float2 _e275 = centred(_e273.xy, box_3);
                float2 iq = (abs(_e275) - ((box_3.zw * 0.5) - (inner_radius).xx));
                float inside = ((length(max(iq, ZeroValuefloat2())) + min(max(iq.x, iq.y), 0.0)) - inner_radius);
                float aa = (slope.x + slope.y);
                if ((box_3.z > 0.0)) {
                    local_7 = (box_3.w > 0.0);
                } else {
                    local_7 = false;
                }
                bool _e310 = local_7;
                float hollow = (_e310 ? saturate((0.5 - (inside / aa))) : 0.0);
                float _e313 = color_1.w;
                color_1.w = (_e313 * max((saturate((0.5 - (distance_ / aa))) - hollow), 0.0));
            } else {
                float _e324 = v_8.shape.z;
                if ((_e324 > 0.0)) {
                    float _e329 = v_8.shape.w;
                    if ((_e329 < 1.5)) {
                        float _e333 = color_1.w;
                        Out _e334 = v_8;
                        const float _e335 = shadow_outside(_e334);
                        color_1.w = (_e333 * _e335);
                    }
                    float _e339 = v_8.shape.z;
                    float x_1 = (distance_ / (_e339 * 1.4142135));
                    float x2_ = (x_1 * x_1);
                    float e_1 = (sign(x_1) * sqrt((1.0 - exp(((-(x2_) * (1.2732395 + (0.147 * x2_))) / (1.0 + (0.147 * x2_)))))));
                    float _e362 = color_1.w;
                    color_1.w = (_e362 * (0.5 - (0.5 * e_1)));
                } else {
                    float dx = slope.x;
                    float dy = slope.y;
                    float _e379 = viewport.z;
                    float aa_1 = max(((radius_1 <= 0.0) ? max(dx, dy) : (dx + dy)), min(0.5, (1.0 / _e379)));
                    float outer = saturate((0.5 - (distance_ / aa_1)));
                    float _e390 = v_8.shape.y;
                    float inner = saturate((0.5 - ((distance_ + _e390) / aa_1)));
                    float _e397 = v_8.border.w;
                    float ba = (_e397 * (outer - inner));
                    float _e401 = color_1.w;
                    float fa = (_e401 * (outer - ba));
                    float alpha = (ba + fa);
                    float4 _e407 = v_8.border;
                    float4 _e410 = color_1;
                    float3 rgb_2 = ((alpha > 0.0) ? (((_e407.xyz * ba) + (_e410.xyz * fa)) / (max(alpha, 1e-5)).xxx) : ZeroValuefloat3());
                    color_1 = float4(rgb_2, alpha);
                }
            }
        }
    }
    float _e430 = v_8.options.y;
    if ((_e430 > 0.5)) {
        tex = given;
        if (!(has_texel)) {
            float2 _e438 = v_8.uv;
            float4 _e439 = atlas.Sample(tex_sampler, _e438);
            tex = _e439;
        }
        float _e442 = v_8.options.y;
        if ((_e442 > 1.5)) {
            premultiplied_1 = true;
            float4 _e446 = color_1;
            float4 _e448 = tex;
            float _e452 = color_1.w;
            rgb = ((_e446.xyz * _e448.xyz) * _e452);
            float _e456 = color_1.w;
            float _e458 = tex.w;
            color_1.w = (_e456 * _e458);
        } else {
            float4 _e460 = color_1;
            float4 _e462 = tex;
            float _e466 = color_1.w;
            float _e468 = tex.w;
            float _e471 = v_8.options.y;
            float4 _e472 = color_1;
            const float _e474 = firmness(_e471, _e472.xyz);
            const float _e475 = firm(_e468, _e474);
            color_1 = float4((_e460.xyz * _e462.xyz), (_e466 * _e475));
        }
    }
    float _e480 = v_8.options.x;
    if ((_e480 > 0.0)) {
        float2 _e484 = v_8.point_;
        float4 _e486 = v_8.fade;
        float4 _e490 = v_8.fade;
        float4 _e493 = v_8.fade;
        float2 _e497 = v_8.point_;
        float2 distance_1 = min((_e484 - _e486.xy), ((_e490.xy + _e493.zw) - _e497));
        float _e505 = v_8.options.x;
        float f_1 = saturate((min(distance_1.x, distance_1.y) / _e505));
        float _e509 = color_1.w;
        color_1.w = (_e509 * f_1);
        float _e511 = scale;
        scale = (_e511 * f_1);
    }
    float _e515 = v_8.mask.x;
    if ((_e515 > 0.5)) {
        float _e520 = v_8.mask.x;
        float4 _e522 = v_8.position;
        const float _e524 = region(_e520, _e522.xy);
        float _e526 = color_1.w;
        color_1.w = (_e526 * _e524);
        float _e528 = scale;
        scale = (_e528 * _e524);
    }
    float _e532 = v_8.mask.x;
    float4 _e533 = color_1;
    float _e536 = color_1.w;
    float _e539 = color_1.w;
    float3 _e541 = rgb;
    float _e542 = scale;
    float _e545 = color_1.w;
    bool _e547 = premultiplied_1;
    const float4 _e549 = tinted(_e532, (_e547 ? float4((_e541 * _e542), _e545) : float4((_e533.xyz * _e536), _e539)));
    return _e549;
}

float4 shade(Out input_1)
{
    const float4 _e3 = shade_texel(input_1, ZeroValuefloat4(), false);
    return _e3;
}

float4 basic(Basic v_9)
{
    if ((v_9.texture_ > 0.5)) {
        float4 tex_1 = atlas.Sample(tex_sampler, v_9.uv);
        const float _e12 = firm(tex_1.w, v_9.firmness);
        float a_3 = (v_9.color.w * _e12);
        return float4(((v_9.color.xyz * tex_1.xyz) * ((v_9.texture_ > 1.5) ? v_9.color.w : a_3)), a_3);
    }
    return float4((v_9.color.xyz * v_9.color.w), v_9.color.w);
}

float zgx_distance(float2 p_3, float2 a_1, float2 b_2)
{
    float2 pa = (p_3 - a_1);
    float2 ba_1 = (b_2 - a_1);
    return length((pa - (ba_1 * clamp((dot(pa, ba_1) / max(dot(ba_1, ba_1), 1e-12)), 0.0, 1.0))));
}

float zgx_join(float d, float2 p_4, float2 v_10, float2 d0_, float2 d1_, float h, float join, float limit)
{
    bool local_8 = (bool)0;
    bool local_9 = (bool)0;
    bool local_10 = (bool)0;
    bool local_11 = (bool)0;

    float turn = ((d0_.x * d1_.y) - (d0_.y * d1_.x));
    if (!((join > 1.5))) {
        local_8 = (abs(turn) < 1e-6);
    } else {
        local_8 = true;
    }
    bool _e24 = local_8;
    if (_e24) {
        return d;
    }
    float side = ((turn > 0.0) ? -1.0 : 1.0);
    float2 n0_ = (float2(-(d0_.y), d0_.x) * side);
    float2 n1_ = (float2(-(d1_.y), d1_.x) * side);
    float2 m = normalize((n0_ + n1_));
    float cos_half = sqrt(max(((1.0 + dot(n0_, n1_)) * 0.5), 0.0));
    float2 q_2 = (p_4 - v_10);
    if ((join < 0.5)) {
        local_9 = (cos_half > 1e-6);
    } else {
        local_9 = false;
    }
    bool _e58 = local_9;
    if (_e58) {
        local_10 = ((1.0 / cos_half) <= limit);
    } else {
        local_10 = false;
    }
    bool _e65 = local_10;
    if (_e65) {
        float2 a_4 = (v_10 + (n0_ * h));
        float2 b_4 = (v_10 + (n1_ * h));
        float2 tip = (v_10 + (m * (h / cos_half)));
        float inside_1 = max(max((dot(q_2, n0_) - h), (dot(q_2, n1_) - h)), max(-(dot(q_2, d0_)), dot(q_2, d1_)));
        const float _e83 = zgx_distance(p_4, a_4, tip);
        const float _e84 = zgx_distance(p_4, tip, b_4);
        float kite = ((inside_1 <= 0.0) ? inside_1 : min(_e83, _e84));
        return min(d, kite);
    }
    if (!((dot(q_2, d0_) < 0.0))) {
        local_11 = (dot(q_2, d1_) > 0.0);
    } else {
        local_11 = true;
    }
    bool _e100 = local_11;
    if (_e100) {
        return d;
    }
    return max(d, min((dot(q_2, m) - (h * cos_half)), ((h + 1.0) - length(q_2))));
}

float zgx_cap(float d_1, float2 p_5, float2 e, float2 out_, float h_1, float cap)
{
    float2 q_3 = (p_5 - e);
    float along_1 = dot(q_3, out_);
    if ((cap < 0.5)) {
        return max(d_1, min(along_1, ((h_1 + 1.0) - length(q_3))));
    }
    if ((cap > 1.5)) {
        return d_1;
    }
    float2 box_4 = (abs(float2((along_1 - (h_1 * 0.5)), dot(q_3, float2(-(out_.y), out_.x)))) - float2((h_1 * 0.5), h_1));
    return min(d_1, (length(max(box_4, (0.0).xx)) + min(max(box_4.x, box_4.y), 0.0)));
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

float4 zgx_inset(Out v_11)
{
    float4 color_2 = (float4)0;

    float _e5 = viewport.z;
    float2 p_8 = (v_11.position.xy / (_e5).xx);
    uint first_1 = (naga_f2u32(v_11.mask.y) - 1u);
    float2 offset = asfloat(points.Load2(first_1*8));
    float sigma = asfloat(points.Load(0+(first_1 + 1u)*8));
    float spread_1 = asfloat(points.Load(4+(first_1 + 1u)*8));
    float4 hole = float4(((v_11.fade.xy + offset) + (spread_1).xx), max((v_11.fade.zw - ((spread_1 * 2.0)).xx), (0.0).xx));
    const float _e49 = zgx_round_box(p_8, hole, max((v_11.border - (spread_1).xxxx), (0.0).xxxx));
    float x_2 = (_e49 / (sigma * 1.4142135));
    float x2_1 = (x_2 * x_2);
    float e_2 = (sign(x_2) * sqrt((1.0 - exp(((-(x2_1) * (1.2732395 + (0.147 * x2_1))) / (1.0 + (0.147 * x2_1)))))));
    float _e74 = viewport.z;
    float aa_2 = max((1.0 / _e74), 0.5);
    const float _e81 = zgx_round_box(p_8, v_11.fade, v_11.border);
    float cover = clamp((0.5 - (_e81 / aa_2)), 0.0, 1.0);
    color_2 = ((float4((v_11.color.xyz * v_11.color.w), v_11.color.w) * (0.5 + (0.5 * e_2))) * cover);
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
    float d_2 = 1000000000.0;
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
    float reach_1 = ((h_2 * max(limit_1, 1.42)) + 1.0);
    const uint _e36 = zgx_seek(first_2, count_1, (p_9.x - reach_1));
    uint lo_1 = ((_e36 == 0u) ? 0u : (_e36 - 1u));
    const uint _e47 = zgx_seek(first_2, count_1, ((p_9.x + reach_1) + 0.001));
    uint hi_1 = min(min(_e47, (count_1 - 1u)), (lo_1 + 32u));
    k_2 = lo_1;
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
            float _e59 = d_2;
            uint _e61 = k_2;
            float2 _e64 = asfloat(points.Load2((first_2 + _e61)*8));
            uint _e66 = k_2;
            float2 _e71 = asfloat(points.Load2(((first_2 + _e66) + 1u)*8));
            const float _e72 = zgx_distance(p_9, _e64, _e71);
            d_2 = min(_e59, _e72);
        }
    }
    float _e77 = d_2;
    d_2 = (_e77 - h_2);
    if ((join_1 < 1.5)) {
        k_3 = max(lo_1, 1u);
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
                float2 a_5 = asfloat(points.Load2(((first_2 + _e87) - 1u)*8));
                uint _e94 = k_3;
                float2 b_5 = asfloat(points.Load2((first_2 + _e94)*8));
                uint _e99 = k_3;
                float2 c_1 = asfloat(points.Load2(((first_2 + _e99) + 1u)*8));
                float _e105 = d_2;
                const float _e110 = zgx_join(_e105, p_9, b_5, normalize((b_5 - a_5)), normalize((c_1 - b_5)), h_2, join_1, limit_1);
                d_2 = _e110;
            }
        }
    }
    if ((cap_1 < 1.5)) {
        if ((lo_1 == 0u)) {
            float _e118 = d_2;
            float2 _e121 = asfloat(points.Load2(first_2*8));
            float2 _e124 = asfloat(points.Load2(first_2*8));
            float2 _e129 = asfloat(points.Load2((first_2 + 1u)*8));
            const float _e132 = zgx_cap(_e118, p_9, _e121, normalize((_e124 - _e129)), h_2, cap_1);
            d_2 = _e132;
        }
        if ((hi_1 == (count_1 - 1u))) {
            float2 e_3 = asfloat(points.Load2(((first_2 + count_1) - 1u)*8));
            float _e142 = d_2;
            float2 _e148 = asfloat(points.Load2(((first_2 + count_1) - 2u)*8));
            const float _e151 = zgx_cap(_e142, p_9, e_3, normalize((e_3 - _e148)), h_2, cap_1);
            d_2 = _e151;
        }
    }
    float _e155 = viewport.z;
    float aa_3 = max((1.0 / _e155), 0.5);
    color_3 = input_2.color;
    float _e162 = color_3.w;
    float _e164 = d_2;
    color_3.w = (_e162 * clamp((0.5 - (_e164 / aa_3)), 0.0, 1.0));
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
    Basic o = (Basic)0;

    float2 corner_2 = float2(float((i_1 & 1u)), float((i_1 >> 1u)));
    float2 p_10 = (rect.xy + (corner_2 * rect.zw));
    float _e21 = viewport.x;
    float _e31 = viewport.y;
    o.position = float4((((p_10.x / _e21) * 2.0) - 1.0), (1.0 - ((p_10.y / _e31) * 2.0)), 0.0, 1.0);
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
