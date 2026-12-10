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

float4 shade_texel(Out input_1, float4 given, bool has_texel)
{
    Out v_7 = (Out)0;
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
        float _e30 = v_7.shape.w;
        if (!((_e30 > 0.5))) {
            float _e38 = v_7.shape.z;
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
        float4 _e46 = v_7.position;
        float4 _e49 = v_7.fade;
        const float2 _e50 = centred(_e46.xy, _e49);
        bool right = (_e50.x > 0.0);
        bool bottom = (_e50.y > 0.0);
        float _e59 = v_7.shape.x;
        corner = _e59;
        float _e63 = v_7.options.w;
        if ((_e63 > 0.5)) {
            float _e68 = v_7.border.x;
            float _e71 = v_7.border.y;
            float _e75 = v_7.border.w;
            float _e78 = v_7.border.z;
            corner = (bottom ? (right ? _e78 : _e75) : (right ? _e71 : _e68));
        }
        float _e81 = corner;
        float _e85 = v_7.fade.z;
        float _e88 = v_7.fade.w;
        float radius_1 = clamp(_e81, 0.0, (min(_e85, _e88) * 0.5));
        float4 _e95 = v_7.fade;
        float2 q_1 = (abs(_e50) - ((_e95.zw * 0.5) - (radius_1).xx));
        float _e104 = v_7.shape.y;
        if ((_e104 > 0.0)) {
            float _e111 = v_7.shape.z;
            local_5 = (_e111 > 0.0);
        } else {
            local_5 = false;
        }
        bool _e115 = local_5;
        if (_e115) {
            float _e120 = v_7.shape.w;
            local_6 = (_e120 < 1.5);
        } else {
            local_6 = false;
        }
        bool _e124 = local_6;
        if (_e124) {
            float _e126 = color_1.w;
            Out _e127 = v_7;
            const float _e128 = shadow_outside(_e127);
            float _e136 = v_7.shape.y;
            float _e143 = v_7.shape.z;
            float _e151 = v_7.shape.z;
            float _e159 = v_7.shape.y;
            float4 _e163 = v_7.options;
            float4 _e171 = atlas.SampleLevel(tex_sampler, ((((float2(float(right), float(bottom)) * (_e136 + 1.0)) + (saturate(((((radius_1 + (4.0 * _e143))).xx - q_1) / ((radius_1 + (8.0 * _e151))).xx)) * _e159)) - _e163.xy) / float2(NagaDimensions2D(atlas))), 0.0);
            color_1.w = (_e126 * (_e128 * dot(_e171.wy, float2(0.99610895, 0.0038910506))));
        } else {
            float2 outside = max(q_1, ZeroValuefloat2());
            float reach = length(outside);
            float distance_ = ((reach + min(max(q_1.x, q_1.y), 0.0)) - radius_1);
            float2 gradient = ((reach > 0.0) ? (outside / (max(reach, 1e-20)).xx) : ((q_1.x > q_1.y) ? float2(1.0, 0.0) : float2(0.0, 1.0)));
            float _e208 = viewport.z;
            float2 slope = (gradient / (_e208).xx);
            float _e213 = v_7.shape.y;
            if ((_e213 < 0.0)) {
                float _e218 = v_7.shape.x;
                uint a_1 = naga_f2u32(_e218);
                float _e222 = v_7.shape.z;
                uint b_2 = naga_f2u32(_e222);
                float4 sides = (float4(float((a_1 & 4095u)), float((a_1 >> 12u)), float((b_2 & 4095u)), float((b_2 >> 12u))) / (16.0).xxxx);
                float across = (right ? sides.y : sides.w);
                float down = (bottom ? sides.z : sides.x);
                float4 _e247 = v_7.fade;
                float4 _e252 = v_7.fade;
                float4 box_2 = float4((_e247.xy + sides.wx), max(((_e252.zw - sides.wx) - sides.yz), ZeroValuefloat2()));
                float inner_radius = clamp((radius_1 - ((across + down) * 0.5)), 0.0, (min(box_2.z, box_2.w) * 0.5));
                float4 _e273 = v_7.position;
                const float2 _e275 = centred(_e273.xy, box_2);
                float2 iq = (abs(_e275) - ((box_2.zw * 0.5) - (inner_radius).xx));
                float inside = ((length(max(iq, ZeroValuefloat2())) + min(max(iq.x, iq.y), 0.0)) - inner_radius);
                float aa = (slope.x + slope.y);
                if ((box_2.z > 0.0)) {
                    local_7 = (box_2.w > 0.0);
                } else {
                    local_7 = false;
                }
                bool _e310 = local_7;
                float hollow = (_e310 ? saturate((0.5 - (inside / aa))) : 0.0);
                float _e313 = color_1.w;
                color_1.w = (_e313 * max((saturate((0.5 - (distance_ / aa))) - hollow), 0.0));
            } else {
                float _e324 = v_7.shape.z;
                if ((_e324 > 0.0)) {
                    float _e329 = v_7.shape.w;
                    if ((_e329 < 1.5)) {
                        float _e333 = color_1.w;
                        Out _e334 = v_7;
                        const float _e335 = shadow_outside(_e334);
                        color_1.w = (_e333 * _e335);
                    }
                    float _e339 = v_7.shape.z;
                    float x = (distance_ / (_e339 * 1.4142135));
                    float x2_ = (x * x);
                    float e = (sign(x) * sqrt((1.0 - exp(((-(x2_) * (1.2732395 + (0.147 * x2_))) / (1.0 + (0.147 * x2_)))))));
                    float _e362 = color_1.w;
                    color_1.w = (_e362 * (0.5 - (0.5 * e)));
                } else {
                    float dx = slope.x;
                    float dy = slope.y;
                    float _e379 = viewport.z;
                    float aa_1 = max(((radius_1 <= 0.0) ? max(dx, dy) : (dx + dy)), min(0.5, (1.0 / _e379)));
                    float outer = saturate((0.5 - (distance_ / aa_1)));
                    float _e390 = v_7.shape.y;
                    float inner = saturate((0.5 - ((distance_ + _e390) / aa_1)));
                    float _e397 = v_7.border.w;
                    float ba = (_e397 * (outer - inner));
                    float _e401 = color_1.w;
                    float fa = (_e401 * (outer - ba));
                    float alpha = (ba + fa);
                    float4 _e407 = v_7.border;
                    float4 _e410 = color_1;
                    float3 rgb_2 = ((alpha > 0.0) ? (((_e407.xyz * ba) + (_e410.xyz * fa)) / (max(alpha, 1e-5)).xxx) : ZeroValuefloat3());
                    color_1 = float4(rgb_2, alpha);
                }
            }
        }
    }
    float _e430 = v_7.options.y;
    if ((_e430 > 0.5)) {
        tex_1 = given;
        if (!(has_texel)) {
            float2 _e438 = v_7.uv;
            float4 _e439 = atlas.Sample(tex_sampler, _e438);
            tex_1 = _e439;
        }
        float _e442 = v_7.options.y;
        if ((_e442 > 1.5)) {
            premultiplied_1 = true;
            float4 _e446 = color_1;
            float4 _e448 = tex_1;
            float _e452 = color_1.w;
            rgb = ((_e446.xyz * _e448.xyz) * _e452);
            float _e456 = color_1.w;
            float _e458 = tex_1.w;
            color_1.w = (_e456 * _e458);
        } else {
            float4 _e460 = color_1;
            float4 _e462 = tex_1;
            float _e466 = color_1.w;
            float _e468 = tex_1.w;
            float _e471 = v_7.options.y;
            float4 _e472 = color_1;
            const float _e474 = firmness(_e471, _e472.xyz);
            const float _e475 = firm(_e468, _e474);
            color_1 = float4((_e460.xyz * _e462.xyz), (_e466 * _e475));
        }
    }
    float _e480 = v_7.options.x;
    if ((_e480 > 0.0)) {
        float2 _e484 = v_7.point_;
        float4 _e486 = v_7.fade;
        float4 _e490 = v_7.fade;
        float4 _e493 = v_7.fade;
        float2 _e497 = v_7.point_;
        float2 distance_1 = min((_e484 - _e486.xy), ((_e490.xy + _e493.zw) - _e497));
        float _e505 = v_7.options.x;
        float f_1 = saturate((min(distance_1.x, distance_1.y) / _e505));
        float _e509 = color_1.w;
        color_1.w = (_e509 * f_1);
        float _e511 = scale;
        scale = (_e511 * f_1);
    }
    float _e515 = v_7.mask.x;
    if ((_e515 > 0.5)) {
        float _e520 = v_7.mask.x;
        float4 _e522 = v_7.position;
        const float _e524 = region(_e520, _e522.xy);
        float _e526 = color_1.w;
        color_1.w = (_e526 * _e524);
        float _e528 = scale;
        scale = (_e528 * _e524);
    }
    float _e532 = v_7.mask.x;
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

float4 shade(Out input_2)
{
    const float4 _e3 = shade_texel(input_2, ZeroValuefloat4(), false);
    return _e3;
}

float4 basic(Basic v_8)
{
    if ((v_8.texture_ > 0.5)) {
        float4 tex_2 = atlas.Sample(tex_sampler, v_8.uv);
        const float _e12 = firm(tex_2.w, v_8.firmness);
        float a_2 = (v_8.color.w * _e12);
        return float4(((v_8.color.xyz * tex_2.xyz) * ((v_8.texture_ > 1.5) ? v_8.color.w : a_2)), a_2);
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
    bool local_8 = (bool)0;

    float _e7 = viewport.z;
    float size = ((v_9.options.y - 2.0) * _e7);
    float3 reveal = v_9.color.xyz;
    float2 cell_size = (float2(6.0, 8.0) * size);
    float2 cell = floor((v_9.position.xy / cell_size));
    float2 to_centre = (((cell + (0.5).xx) * cell_size) - v_9.position.xy);
    float2 _e30 = ddx_fine(v_9.uv);
    float2 _e35 = ddy_fine(v_9.uv);
    float4 at_1 = atlas.SampleLevel(tex_sampler, ((v_9.uv + (_e30 * to_centre.x)) + (_e35 * to_centre.y)), 0.0);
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
    uint2 fp = naga_f2u32(floor(((v_9.position.xy - (cell * cell_size)) / (size).xx)));
    if ((fp.x < 5u)) {
        local_8 = (fp.y < 7u);
    } else {
        local_8 = false;
    }
    bool _e224 = local_8;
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
    uint a_3 = (c_3.x ^ c_3.y);
    uint b_3 = c_3.y;
    float bayer = float((((((a_3 & 1u) << 3u) | ((b_3 & 1u) << 2u)) | (a_3 & 2u)) | ((b_3 & 2u) >> 1u)));
    float3 straight_1 = (tex_3.xyz / (tex_3.w).xxx);
    float peak = max(straight_1.x, max(straight_1.y, straight_1.z));
    return float4((((peak > ((bayer + 0.5) / 16.0)) ? (straight_1 / (max(peak, 1e-5)).xxx) : (straight_1 * 0.08)) * tex_3.w), tex_3.w);
}

float4 supersampled(Out v_11)
{
    float2 dx_1 = ddx_fine(v_11.uv);
    float2 dy_1 = ddy_fine(v_11.uv);
    float2 x_1 = float2((length(float2(dx_1.x, dy_1.x)) * 0.25), 0.0);
    float2 y = float2(0.0, (length(float2(dx_1.y, dy_1.y)) * 0.25));
    float4 _e27 = atlas.SampleLevel(tex_sampler, ((v_11.uv - x_1) - y), 0.0);
    float4 _e34 = atlas.SampleLevel(tex_sampler, ((v_11.uv + x_1) - y), 0.0);
    float4 _e42 = atlas.SampleLevel(tex_sampler, ((v_11.uv - x_1) + y), 0.0);
    float4 _e50 = atlas.SampleLevel(tex_sampler, ((v_11.uv + x_1) + y), 0.0);
    float4 s = (((_e27 + _e34) + _e42) + _e50);
    return (s * 0.25);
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
    if ((_e10 < -1.5)) {
        Out _e13 = v_5;
        const float4 _e14 = supersampled(_e13);
        tex = _e14;
    } else {
        float _e17 = v_5.options.w;
        if ((_e17 < -0.5)) {
            Out _e20 = v_5;
            const float4 _e21 = characters(_e20);
            tex = _e21;
            float _e28 = v_5.color.w;
            v_5.color = float4(1.0, 1.0, 1.0, _e28);
        } else {
            Out _e30 = v_5;
            const float4 _e31 = dithered(_e30);
            tex = _e31;
        }
    }
    Out _e32 = v_5;
    float4 _e33 = tex;
    const float4 _e35 = shade_texel(_e32, _e33, true);
    return _e35;
}
