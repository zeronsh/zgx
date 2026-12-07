// zgx entry points: fs=fs fs_basic=fs_basic fs_basic_both=fs_basic_both fs_both=fs_both vs=vs vs_basic=vs_basic
// language: metal2.4
#include <metal_stdlib>
#include <simd/simd.h>

using metal::uint;

struct _mslBufferSizes {
    uint size2;
};

struct Vertex {
    metal::float4 rect;
    metal::float4 uv;
    metal::float4 color;
    metal::float4 fade;
    metal::float4 options;
    metal::float4 shape;
    metal::float4 border;
    metal::float4 mask;
};
struct Out {
    metal::float4 position;
    metal::float2 uv;
    char _pad2[8];
    metal::float4 color;
    metal::float2 point;
    char _pad4[8];
    metal::float4 fade;
    metal::float4 options;
    metal::float4 shape;
    metal::float4 border;
    metal::float4 mask;
};
struct Region {
    metal::float4 round0_;
    metal::float4 radii0_;
    metal::float4 round1_;
    metal::float4 radii1_;
    metal::float4 fade_box;
    metal::float4 fade;
    metal::float4 color0_;
    metal::float4 color1_;
    metal::float4 color2_;
    metal::float4 tint;
};
typedef Region type_6[1];
struct Both {
    metal::float4 retained;
    metal::float4 drawable;
};
struct Basic {
    metal::float4 position;
    metal::float2 uv;
    char _pad2[8];
    metal::float4 color;
    float texture;
    float firmness;
    char _pad5[8];
};

float firmness(
    float options_y,
    metal::float3 text
) {
    bool local = {};
    if (!((options_y < 1.1))) {
        local = options_y > 1.5;
    } else {
        local = true;
    }
    bool _e10 = local;
    if (_e10) {
        return 0.0;
    }
    return metal::clamp(metal::dot(text, metal::float3(0.2126, 0.7152, 0.0722)) * 2.0, 0.0, 1.0);
}

float firm(
    float a,
    float k
) {
    return a + (((k * 0.67) * a) * (1.0 - a));
}

float rounded(
    metal::float4 b,
    metal::float4 r,
    float feather,
    metal::float2 p,
    constant metal::float4& viewport
) {
    if (b.z < 0.0) {
        return 1.0;
    }
    metal::float2 half_ = b.zw * 0.5;
    metal::float2 q = (p - b.xy) - half_;
    float radius_1 = (q.y < 0.0) ? ((q.x > 0.0) ? r.y : r.x) : ((q.x > 0.0) ? r.z : r.w);
    metal::float2 d_1 = (metal::abs(q) - half_) + metal::float2(radius_1);
    float sdf = (metal::length(metal::max(d_1, metal::float2(0.0))) + metal::min(metal::max(d_1.x, d_1.y), 0.0)) - radius_1;
    if (feather > 0.0) {
        float t = metal::clamp(-(sdf) / feather, 0.0, 1.0);
        return (t * t) * (3.0 - (2.0 * t));
    }
    float _e60 = viewport.z;
    return metal::clamp(0.5 - (sdf * _e60), 0.0, 1.0);
}

uint naga_f2u32(float value) {
    return static_cast<uint>(metal::clamp(value, 0.0, 4294967000.0));
}

metal::float4 tinted(
    float index,
    metal::float4 premultiplied,
    device type_6 const& regions,
    constant _mslBufferSizes& _buffer_sizes
) {
    bool local_1 = {};
    if (index < 0.5) {
        return premultiplied;
    }
    Region g = regions[naga_f2u32(index) - 1u];
    if (!((g.tint.x < 0.5))) {
        local_1 = premultiplied.w <= 0.0;
    } else {
        local_1 = true;
    }
    bool _e21 = local_1;
    if (_e21) {
        return premultiplied;
    }
    metal::float4 c = metal::float4(premultiplied.xyz / metal::float3(premultiplied.w), 1.0);
    metal::float3 rgb_1 = metal::clamp(metal::float3(metal::dot(g.color0_, c), metal::dot(g.color1_, c), metal::dot(g.color2_, c)), metal::float3(0.0), metal::float3(1.0));
    return metal::float4(rgb_1 * premultiplied.w, premultiplied.w);
}

float faded(
    metal::float4 b_1,
    metal::float4 f,
    metal::float2 p_1
) {
    metal::float4 t_1 = metal::clamp(metal::float4(p_1.y - b_1.y, b_1.z - p_1.x, b_1.w - p_1.y, p_1.x - b_1.x) / f, metal::float4(0.0), metal::float4(1.0));
    metal::float4 k_2 = metal::select(metal::float4(1.0), (t_1 * t_1) * (metal::float4(3.0) - (2.0 * t_1)), f > metal::float4(0.0));
    return ((k_2.x * k_2.y) * k_2.z) * k_2.w;
}

float region(
    float index_1,
    metal::float2 position_1,
    constant metal::float4& viewport,
    device type_6 const& regions,
    constant _mslBufferSizes& _buffer_sizes
) {
    float k_1 = {};
    Region g_1 = regions[naga_f2u32(index_1) - 1u];
    float _e10 = viewport.z;
    metal::float2 p_2 = position_1 / metal::float2(_e10);
    float _e17 = rounded(g_1.round0_, g_1.radii0_, g_1.tint.y, p_2, viewport);
    float _e22 = rounded(g_1.round1_, g_1.radii1_, g_1.tint.z, p_2, viewport);
    k_1 = _e17 * _e22;
    float _e25 = k_1;
    float _e28 = faded(g_1.fade_box, g_1.fade, p_2);
    k_1 = _e25 * _e28;
    if (g_1.tint.w > 0.5) {
        Region o_2 = regions[naga_f2u32(g_1.tint.w) - 1u];
        float _e42 = k_1;
        float _e45 = faded(o_2.fade_box, o_2.fade, p_2);
        k_1 = _e42 * _e45;
    }
    float _e47 = k_1;
    return _e47;
}

metal::float2 shadow_erf(
    metal::float2 x
) {
    metal::float2 z = metal::abs(x);
    metal::float2 d_2 = metal::float2(1.0) + (z * (metal::float2(0.07052308) + (z * (metal::float2(0.04228201) + (z * (metal::float2(0.009270527) + (z * (metal::float2(0.0001520143) + (z * (metal::float2(0.0002765672) + (z * 0.0000430638)))))))))));
    metal::float2 d2_ = d_2 * d_2;
    metal::float2 d4_ = d2_ * d2_;
    metal::float2 d8_ = d4_ * d4_;
    return metal::sign(x) * (metal::float2(1.0) - (metal::float2(1.0) / (d8_ * d8_)));
}

float shadow_notch(
    metal::float2 d,
    float radius,
    float sigma,
    metal::float2 origin,
    float side,
    metal::float2 size,
    metal::texture2d<float, metal::access::sample> atlas,
    metal::sampler tex_sampler
) {
    bool local_2 = {};
    if (!((radius <= 0.0))) {
        local_2 = metal::max(d.x, d.y) >= (radius + (3.0 * sigma));
    } else {
        local_2 = true;
    }
    bool _e19 = local_2;
    if (_e19) {
        return 0.0;
    }
    metal::float2 t_2 = (metal::clamp((d + metal::float2(3.0 * sigma)) / metal::float2(radius + (6.0 * sigma)), metal::float2(0.0), metal::float2(1.0)) * (side - 1.0)) + metal::float2(0.5);
    metal::float4 s = atlas.sample(tex_sampler, (origin + t_2) / size, metal::level(0.0));
    return (s.w * 0.99610895) + (s.y * 0.0038910506);
}

float shadow_tiled(
    metal::float2 at,
    metal::float4 box,
    metal::float4 radii,
    float sigma_1,
    float tile,
    constant metal::float4& viewport,
    metal::texture2d<float, metal::access::sample> atlas,
    metal::sampler tex_sampler
) {
    metal::float2 ef = metal::float2(1.0);
    float cover = {};
    bool local_3 = {};
    float _e12 = viewport.z;
    metal::float2 middle = metal::rint(((box.xy + (box.zw * 0.5)) * _e12) * 64.0) / metal::float2(64.0);
    float _e23 = viewport.z;
    metal::float2 p_3 = (at - middle) / metal::float2(_e23);
    metal::float2 half_1 = box.zw * 0.5;
    metal::float4 into = metal::float4(p_3.x + half_1.x, half_1.x - p_3.x, p_3.y + half_1.y, half_1.y - p_3.y);
    metal::float2 near = metal::min(into.xz, into.yw);
    metal::float2 far = metal::max(into.xz, into.yw);
    float a_1 = 0.70710677 / sigma_1;
    metal::float4 r_1 = metal::min(radii, metal::float4(metal::min(half_1.x, half_1.y)));
    float reach = metal::max(metal::max(r_1.x, r_1.y), metal::max(r_1.z, r_1.w)) + (3.0 * sigma_1);
    float lo = metal::min(near.x, near.y);
    if (metal::min(metal::min(far.x, far.y), metal::max(near.x, near.y)) >= metal::max(reach, 4.1 * sigma_1)) {
        metal::float2 _e81 = shadow_erf(metal::float2(lo * a_1));
        return 0.5 + (0.5 * _e81.x);
    }
    metal::float2 _e88 = shadow_erf(near * a_1);
    if ((metal::min(far.x, far.y) * a_1) < 2.9) {
        metal::float2 _e99 = shadow_erf(far * a_1);
        ef = _e99;
    }
    float _e102 = ef.x;
    float _e108 = ef.y;
    cover = (0.25 * (_e88.x + _e102)) * (_e88.y + _e108);
    uint k_3 = naga_f2u32(tile) - 1u;
    float side_1 = static_cast<float>(((k_3 >> 20u) & 3u) + 1u) * 32.0;
    metal::float2 origin_1 = metal::float2(static_cast<float>((k_3 >> 10u) & 1023u), static_cast<float>(k_3 & 1023u)) * 2.0;
    float apart = ((k_3 & 4194304u) != 0u) ? 0.0 : side_1;
    metal::float2 size_1 = static_cast<metal::float2>(metal::uint2(atlas.get_width(), atlas.get_height()));
    if (far.x >= reach) {
        local_3 = far.y >= reach;
    } else {
        local_3 = false;
    }
    bool _e151 = local_3;
    if (_e151) {
        bool right = p_3.x > 0.0;
        bool bottom = p_3.y > 0.0;
        float radius_2 = bottom ? (right ? r_1.z : r_1.w) : (right ? r_1.y : r_1.x);
        float _e165 = cover;
        float _e172 = shadow_notch(near, radius_2, sigma_1, origin_1 + metal::select(metal::float2(0.0), metal::float2(apart), metal::bool2(right, bottom)), side_1, size_1, atlas, tex_sampler);
        cover = _e165 - _e172;
    } else {
        float _e174 = cover;
        float _e177 = shadow_notch(into.xz, r_1.x, sigma_1, origin_1, side_1, size_1, atlas, tex_sampler);
        cover = _e174 - _e177;
        float _e179 = cover;
        float _e185 = shadow_notch(into.yz, r_1.y, sigma_1, origin_1 + metal::float2(apart, 0.0), side_1, size_1, atlas, tex_sampler);
        cover = _e179 - _e185;
        float _e187 = cover;
        float _e192 = shadow_notch(into.yw, r_1.z, sigma_1, origin_1 + metal::float2(apart), side_1, size_1, atlas, tex_sampler);
        cover = _e187 - _e192;
        float _e194 = cover;
        float _e200 = shadow_notch(into.xw, r_1.w, sigma_1, origin_1 + metal::float2(0.0, apart), side_1, size_1, atlas, tex_sampler);
        cover = _e194 - _e200;
    }
    float _e202 = cover;
    return metal::max(_e202, 0.0);
}

float shadow_outside(
    Out v_5,
    constant metal::float4& viewport
) {
    float spread = v_5.mask.y;
    metal::float4 box_2 = metal::float4((v_5.fade.xy - v_5.uv) + metal::float2(spread), v_5.fade.zw - metal::float2(2.0 * spread));
    metal::float4 radii_1 = metal::select(metal::float4(v_5.shape.x), v_5.border - metal::float4(spread), v_5.border > metal::float4(0.0));
    float _e29 = rounded(box_2, radii_1, 0.0, v_5.point, viewport);
    return 1.0 - _e29;
}

metal::float2 centred(
    metal::float2 at_1,
    metal::float4 box_1,
    constant metal::float4& viewport
) {
    float _e9 = viewport.z;
    metal::float2 middle_1 = metal::rint(((box_1.xy + (box_1.zw * 0.5)) * _e9) * 64.0) / metal::float2(64.0);
    float _e21 = viewport.z;
    return metal::abs(at_1 - middle_1) / metal::float2(_e21);
}

metal::float4 shade_texel(
    Out input,
    metal::float4 given,
    bool has_texel,
    constant metal::float4& viewport,
    metal::texture2d<float, metal::access::sample> atlas,
    device type_6 const& regions,
    metal::sampler tex_sampler,
    constant _mslBufferSizes& _buffer_sizes
) {
    Out v_6 = {};
    metal::float4 color_1 = {};
    bool local_4 = {};
    bool local_5 = {};
    bool local_6 = {};
    bool local_7 = {};
    bool local_8 = {};
    float corner = {};
    bool local_9 = {};
    bool premultiplied_1 = false;
    metal::float3 rgb = metal::float3(0.0);
    float scale = 1.0;
    metal::float4 tex = {};
    v_6 = input;
    float _e6 = v_6.options.z;
    if (_e6 < 0.5) {
        metal::float4 _e11 = v_6.position;
        float _e15 = viewport.z;
        v_6.point = _e11.xy / metal::float2(_e15);
    }
    metal::float4 _e19 = v_6.color;
    color_1 = _e19;
    float _e23 = v_6.options.z;
    if (_e23 < 0.5) {
        float _e30 = v_6.shape.z;
        local_4 = _e30 > 0.0;
    } else {
        local_4 = false;
    }
    bool _e34 = local_4;
    if (_e34) {
        float _e39 = v_6.shape.y;
        local_5 = _e39 > 0.5;
    } else {
        local_5 = false;
    }
    bool _e43 = local_5;
    if (_e43) {
        float _e48 = v_6.shape.w;
        local_6 = _e48 < 1.5;
    } else {
        local_6 = false;
    }
    bool _e52 = local_6;
    if (_e52) {
        float _e54 = color_1.w;
        Out _e55 = v_6;
        float _e56 = shadow_outside(_e55, viewport);
        metal::float4 _e58 = v_6.position;
        metal::float4 _e61 = v_6.fade;
        metal::float4 _e63 = v_6.border;
        float _e66 = v_6.shape.z;
        float _e69 = v_6.shape.y;
        float _e70 = shadow_tiled(_e58.xy, _e61, _e63, _e66, _e69, viewport, atlas, tex_sampler);
        color_1.w = _e54 * (_e56 * _e70);
    } else {
        float _e75 = v_6.options.z;
        if (_e75 < 0.5) {
            float _e82 = v_6.shape.w;
            if (!((_e82 > 0.5))) {
                float _e90 = v_6.shape.z;
                local_8 = _e90 > 0.0;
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
            float _e99 = v_6.point.x;
            float _e102 = v_6.fade.x;
            float _e105 = v_6.fade.z;
            bool right_1 = _e99 > (_e102 + (_e105 * 0.5));
            float _e112 = v_6.point.y;
            float _e115 = v_6.fade.y;
            float _e118 = v_6.fade.w;
            bool bottom_1 = _e112 > (_e115 + (_e118 * 0.5));
            float _e125 = v_6.shape.x;
            corner = _e125;
            float _e129 = v_6.options.w;
            if (_e129 > 0.5) {
                float _e134 = v_6.border.x;
                float _e137 = v_6.border.y;
                float _e141 = v_6.border.w;
                float _e144 = v_6.border.z;
                corner = bottom_1 ? (right_1 ? _e144 : _e141) : (right_1 ? _e137 : _e134);
            }
            float _e147 = corner;
            float _e150 = v_6.fade.z;
            float _e153 = v_6.fade.w;
            float radius_3 = metal::clamp(_e147, 0.0, metal::min(_e150, _e153) * 0.5);
            metal::float4 _e160 = v_6.position;
            metal::float4 _e163 = v_6.fade;
            metal::float2 _e164 = centred(_e160.xy, _e163, viewport);
            metal::float4 _e166 = v_6.fade;
            metal::float2 q_1 = _e164 - ((_e166.zw * 0.5) - metal::float2(radius_3));
            metal::float2 outside = metal::max(q_1, metal::float2(0.0));
            float reach_1 = metal::length(outside);
            float distance = (reach_1 + metal::min(metal::max(q_1.x, q_1.y), 0.0)) - radius_3;
            metal::float2 gradient = (reach_1 > 0.0) ? (outside / metal::float2(metal::max(reach_1, 0.00000000000000000001))) : ((q_1.x > q_1.y) ? metal::float2(1.0, 0.0) : metal::float2(0.0, 1.0));
            float _e203 = viewport.z;
            metal::float2 slope = gradient / metal::float2(_e203);
            float _e208 = v_6.shape.y;
            if (_e208 < 0.0) {
                float _e213 = v_6.shape.x;
                uint a_2 = naga_f2u32(_e213);
                float _e217 = v_6.shape.z;
                uint b_2 = naga_f2u32(_e217);
                metal::float4 sides = metal::float4(static_cast<float>(a_2 & 4095u), static_cast<float>(a_2 >> 12u), static_cast<float>(b_2 & 4095u), static_cast<float>(b_2 >> 12u)) / metal::float4(16.0);
                float across = right_1 ? sides.y : sides.w;
                float down = bottom_1 ? sides.z : sides.x;
                metal::float4 _e242 = v_6.fade;
                metal::float4 _e247 = v_6.fade;
                metal::float4 box_3 = metal::float4(_e242.xy + sides.wx, metal::max((_e247.zw - sides.wx) - sides.yz, metal::float2(0.0)));
                float inner_radius = metal::clamp(radius_3 - ((across + down) * 0.5), 0.0, metal::min(box_3.z, box_3.w) * 0.5);
                metal::float4 _e269 = v_6.position;
                metal::float2 _e271 = centred(_e269.xy, box_3, viewport);
                metal::float2 iq = _e271 - ((box_3.zw * 0.5) - metal::float2(inner_radius));
                float inside = (metal::length(metal::max(iq, metal::float2(0.0))) + metal::min(metal::max(iq.x, iq.y), 0.0)) - inner_radius;
                float aa = metal::max(slope.x + slope.y, 0.5);
                if (box_3.z > 0.0) {
                    local_9 = box_3.w > 0.0;
                } else {
                    local_9 = false;
                }
                bool _e309 = local_9;
                float hollow = _e309 ? metal::clamp(0.5 - (inside / aa), 0.0, 1.0) : 0.0;
                float _e313 = color_1.w;
                color_1.w = _e313 * metal::max(metal::clamp(0.5 - (distance / aa), 0.0, 1.0) - hollow, 0.0);
            } else {
                float _e326 = v_6.shape.z;
                if (_e326 > 0.0) {
                    float _e331 = v_6.shape.w;
                    if (_e331 < 1.5) {
                        float _e335 = color_1.w;
                        Out _e336 = v_6;
                        float _e337 = shadow_outside(_e336, viewport);
                        color_1.w = _e335 * _e337;
                    }
                    float _e341 = v_6.shape.z;
                    float x_1 = distance / (_e341 * 1.4142135);
                    float x2_ = x_1 * x_1;
                    float e = metal::sign(x_1) * metal::sqrt(1.0 - metal::exp((-(x2_) * (1.2732395 + (0.147 * x2_))) / (1.0 + (0.147 * x2_))));
                    float _e364 = color_1.w;
                    color_1.w = _e364 * (0.5 - (0.5 * e));
                } else {
                    float dx = slope.x;
                    float dy = slope.y;
                    float aa_1 = metal::max((radius_3 <= 0.0) ? metal::max(dx, dy) : (dx + dy), 0.5);
                    float outer = metal::clamp(0.5 - (distance / aa_1), 0.0, 1.0);
                    float _e387 = v_6.shape.y;
                    float inner = metal::clamp(0.5 - ((distance + _e387) / aa_1), 0.0, 1.0);
                    float _e397 = v_6.border.w;
                    float ba = _e397 * (outer - inner);
                    float _e401 = color_1.w;
                    float fa = _e401 * (outer - ba);
                    float alpha = ba + fa;
                    metal::float4 _e406 = v_6.border;
                    metal::float4 _e409 = color_1;
                    metal::float3 rgb_2 = (alpha > 0.0) ? (((_e406.xyz * ba) + (_e409.xyz * fa)) / metal::float3(metal::max(alpha, 0.00001))) : metal::float3(0.0);
                    color_1 = metal::float4(rgb_2, alpha);
                }
            }
        }
    }
    float _e432 = v_6.options.y;
    if (_e432 > 0.5) {
        tex = given;
        if (!(has_texel)) {
            metal::float2 _e440 = v_6.uv;
            metal::float4 _e441 = atlas.sample(tex_sampler, _e440);
            tex = _e441;
        }
        float _e444 = v_6.options.y;
        if (_e444 > 1.5) {
            premultiplied_1 = true;
            metal::float4 _e448 = color_1;
            metal::float4 _e450 = tex;
            float _e454 = color_1.w;
            rgb = (_e448.xyz * _e450.xyz) * _e454;
            float _e458 = color_1.w;
            float _e460 = tex.w;
            color_1.w = _e458 * _e460;
        } else {
            metal::float4 _e462 = color_1;
            metal::float4 _e464 = tex;
            float _e468 = color_1.w;
            float _e470 = tex.w;
            float _e473 = v_6.options.y;
            metal::float4 _e474 = color_1;
            float _e476 = firmness(_e473, _e474.xyz);
            float _e477 = firm(_e470, _e476);
            color_1 = metal::float4(_e462.xyz * _e464.xyz, _e468 * _e477);
        }
    }
    float _e482 = v_6.options.x;
    if (_e482 > 0.0) {
        metal::float2 _e486 = v_6.point;
        metal::float4 _e488 = v_6.fade;
        metal::float4 _e492 = v_6.fade;
        metal::float4 _e495 = v_6.fade;
        metal::float2 _e499 = v_6.point;
        metal::float2 distance_1 = metal::min(_e486 - _e488.xy, (_e492.xy + _e495.zw) - _e499);
        float _e507 = v_6.options.x;
        float f_1 = metal::clamp(metal::min(distance_1.x, distance_1.y) / _e507, 0.0, 1.0);
        float _e513 = color_1.w;
        color_1.w = _e513 * f_1;
        float _e515 = scale;
        scale = _e515 * f_1;
    }
    float _e519 = v_6.mask.x;
    if (_e519 > 0.5) {
        float _e524 = v_6.mask.x;
        metal::float4 _e526 = v_6.position;
        float _e528 = region(_e524, _e526.xy, viewport, regions, _buffer_sizes);
        float _e530 = color_1.w;
        color_1.w = _e530 * _e528;
        float _e532 = scale;
        scale = _e532 * _e528;
    }
    float _e536 = v_6.mask.x;
    metal::float4 _e537 = color_1;
    float _e540 = color_1.w;
    float _e543 = color_1.w;
    metal::float3 _e545 = rgb;
    float _e546 = scale;
    float _e549 = color_1.w;
    bool _e551 = premultiplied_1;
    metal::float4 _e553 = tinted(_e536, _e551 ? metal::float4(_e545 * _e546, _e549) : metal::float4(_e537.xyz * _e540, _e543), regions, _buffer_sizes);
    return _e553;
}

metal::float4 shade(
    Out input_1,
    constant metal::float4& viewport,
    metal::texture2d<float, metal::access::sample> atlas,
    device type_6 const& regions,
    metal::sampler tex_sampler,
    constant _mslBufferSizes& _buffer_sizes
) {
    metal::float4 _e4 = shade_texel(input_1, metal::float4(0.0), false, viewport, atlas, regions, tex_sampler, _buffer_sizes);
    return _e4;
}

metal::float4 basic(
    Basic v_7,
    metal::texture2d<float, metal::access::sample> atlas,
    metal::sampler tex_sampler
) {
    if (v_7.texture > 0.5) {
        metal::float4 tex_1 = atlas.sample(tex_sampler, v_7.uv);
        float _e12 = firm(tex_1.w, v_7.firmness);
        float a_3 = v_7.color.w * _e12;
        return metal::float4((v_7.color.xyz * tex_1.xyz) * ((v_7.texture > 1.5) ? v_7.color.w : a_3), a_3);
    }
    return metal::float4(v_7.color.xyz * v_7.color.w, v_7.color.w);
}

struct vsInput {
    metal::float4 rect [[attribute(0)]];
    metal::float4 uv [[attribute(1)]];
    metal::float4 color [[attribute(2)]];
    metal::float4 fade [[attribute(3)]];
    metal::float4 options [[attribute(4)]];
    metal::float4 shape [[attribute(5)]];
    metal::float4 border [[attribute(6)]];
    metal::float4 mask [[attribute(7)]];
};
struct vsOutput {
    metal::float4 position [[position]];
    metal::float2 uv [[user(loc0), center_perspective]];
    metal::float4 color [[user(loc1), flat]];
    metal::float2 point [[user(loc2), center_perspective]];
    metal::float4 fade [[user(loc3), flat]];
    metal::float4 options [[user(loc4), flat]];
    metal::float4 shape [[user(loc5), flat]];
    metal::float4 border [[user(loc6), flat]];
    metal::float4 mask [[user(loc7), flat]];
};
vertex vsOutput vs(
  vsInput varyings [[stage_in]]
, uint i [[vertex_id]]
, constant metal::float4& viewport [[buffer(0)]]
) {
    const Vertex v = { varyings.rect, varyings.uv, varyings.color, varyings.fade, varyings.options, varyings.shape, varyings.border, varyings.mask };
    metal::float2 position = {};
    float w = 1.0;
    Out o = {};
    metal::float2 corner_1 = metal::float2(static_cast<float>(i & 1u), static_cast<float>(i >> 1u));
    metal::float2 p_4 = v.rect.xy + (corner_1 * v.rect.zw);
    position = p_4;
    if (v.options.z > 0.5) {
        position = metal::float2(metal::dot(v.shape.xy, p_4) + v.border.x, metal::dot(v.shape.zw, p_4) + v.border.y);
    }
    if (v.options.z > 1.5) {
        w = metal::max(metal::dot(v.border.zw, p_4) + 1.0, 0.0001);
    }
    float _e49 = position.x;
    float _e52 = viewport.x;
    float _e56 = w;
    float _e58 = w;
    float _e60 = position.y;
    float _e63 = viewport.y;
    float _e68 = w;
    o.position = metal::float4(((_e49 / _e52) * 2.0) - _e56, _e58 - ((_e60 / _e63) * 2.0), 0.0, _e68);
    o.uv = v.uv.xy + (corner_1 * v.uv.zw);
    o.color = v.color;
    o.point = p_4;
    o.fade = v.fade;
    o.options = v.options;
    o.shape = v.shape;
    o.border = v.border;
    o.mask = v.mask;
    Out _e91 = o;
    const auto _tmp = _e91;
    return vsOutput { _tmp.position, _tmp.uv, _tmp.color, _tmp.point, _tmp.fade, _tmp.options, _tmp.shape, _tmp.border, _tmp.mask };
}


struct fsInput {
    metal::float2 uv [[user(loc0), center_perspective]];
    metal::float4 color [[user(loc1), flat]];
    metal::float2 point [[user(loc2), center_perspective]];
    metal::float4 fade [[user(loc3), flat]];
    metal::float4 options [[user(loc4), flat]];
    metal::float4 shape [[user(loc5), flat]];
    metal::float4 border [[user(loc6), flat]];
    metal::float4 mask [[user(loc7), flat]];
};
struct fsOutput {
    metal::float4 member_1 [[color(0)]];
};
fragment fsOutput fs(
  fsInput varyings_1 [[stage_in]]
, metal::float4 position_2 [[position]]
, constant metal::float4& viewport [[buffer(0)]]
, metal::texture2d<float, metal::access::sample> atlas [[texture(0)]]
, device type_6 const& regions [[buffer(2)]]
, constant _mslBufferSizes& _buffer_sizes [[buffer(3)]]
) {
    constexpr metal::sampler tex_sampler(
        metal::s_address::clamp_to_edge,
        metal::t_address::clamp_to_edge,
        metal::r_address::clamp_to_edge,
        metal::mag_filter::linear,
        metal::min_filter::linear,
        metal::coord::normalized
    );
    const Out v_1 = { position_2, varyings_1.uv, {}, varyings_1.color, varyings_1.point, {}, varyings_1.fade, varyings_1.options, varyings_1.shape, varyings_1.border, varyings_1.mask };
    metal::float4 _e1 = shade(v_1, viewport, atlas, regions, tex_sampler, _buffer_sizes);
    return fsOutput { _e1 };
}


struct fs_bothInput {
    metal::float2 uv [[user(loc0), center_perspective]];
    metal::float4 color [[user(loc1), flat]];
    metal::float2 point [[user(loc2), center_perspective]];
    metal::float4 fade [[user(loc3), flat]];
    metal::float4 options [[user(loc4), flat]];
    metal::float4 shape [[user(loc5), flat]];
    metal::float4 border [[user(loc6), flat]];
    metal::float4 mask [[user(loc7), flat]];
};
struct fs_bothOutput {
    metal::float4 retained [[color(0)]];
    metal::float4 drawable [[color(1)]];
};
fragment fs_bothOutput fs_both(
  fs_bothInput varyings_2 [[stage_in]]
, metal::float4 position_3 [[position]]
, constant metal::float4& viewport [[buffer(0)]]
, metal::texture2d<float, metal::access::sample> atlas [[texture(0)]]
, device type_6 const& regions [[buffer(2)]]
, constant _mslBufferSizes& _buffer_sizes [[buffer(3)]]
) {
    constexpr metal::sampler tex_sampler(
        metal::s_address::clamp_to_edge,
        metal::t_address::clamp_to_edge,
        metal::r_address::clamp_to_edge,
        metal::mag_filter::linear,
        metal::min_filter::linear,
        metal::coord::normalized
    );
    const Out v_2 = { position_3, varyings_2.uv, {}, varyings_2.color, varyings_2.point, {}, varyings_2.fade, varyings_2.options, varyings_2.shape, varyings_2.border, varyings_2.mask };
    metal::float4 _e1 = shade(v_2, viewport, atlas, regions, tex_sampler, _buffer_sizes);
    const auto _tmp = Both {_e1, _e1};
    return fs_bothOutput { _tmp.retained, _tmp.drawable };
}


struct vs_basicInput {
    metal::float4 rect [[attribute(0)]];
    metal::float4 uv [[attribute(1)]];
    metal::float4 color [[attribute(2)]];
    metal::float4 options [[attribute(4)]];
};
struct vs_basicOutput {
    metal::float4 position [[position]];
    metal::float2 uv [[user(loc0), center_perspective]];
    metal::float4 color [[user(loc1), flat]];
    float texture [[user(loc2), flat]];
    float firmness [[user(loc3), flat]];
};
vertex vs_basicOutput vs_basic(
  vs_basicInput varyings_3 [[stage_in]]
, uint i_1 [[vertex_id]]
, constant metal::float4& viewport [[buffer(0)]]
) {
    const auto rect = varyings_3.rect;
    const auto uv = varyings_3.uv;
    const auto color = varyings_3.color;
    const auto options = varyings_3.options;
    Basic o_1 = {};
    metal::float2 corner_2 = metal::float2(static_cast<float>(i_1 & 1u), static_cast<float>(i_1 >> 1u));
    metal::float2 p_5 = rect.xy + (corner_2 * rect.zw);
    float _e21 = viewport.x;
    float _e30 = viewport.y;
    o_1.position = metal::float4(((p_5.x / _e21) * 2.0) - 1.0, 1.0 - ((p_5.y / _e30) * 2.0), 0.0, 1.0);
    o_1.uv = uv.xy + (corner_2 * uv.zw);
    o_1.color = color;
    o_1.texture = options.y;
    float _e50 = firmness(options.y, color.xyz);
    o_1.firmness = _e50;
    Basic _e51 = o_1;
    const auto _tmp = _e51;
    return vs_basicOutput { _tmp.position, _tmp.uv, _tmp.color, _tmp.texture, _tmp.firmness };
}


struct fs_basicInput {
    metal::float2 uv [[user(loc0), center_perspective]];
    metal::float4 color [[user(loc1), flat]];
    float texture [[user(loc2), flat]];
    float firmness [[user(loc3), flat]];
};
struct fs_basicOutput {
    metal::float4 member_4 [[color(0)]];
};
fragment fs_basicOutput fs_basic(
  fs_basicInput varyings_4 [[stage_in]]
, metal::float4 position_4 [[position]]
, metal::texture2d<float, metal::access::sample> atlas [[texture(0)]]
) {
    constexpr metal::sampler tex_sampler(
        metal::s_address::clamp_to_edge,
        metal::t_address::clamp_to_edge,
        metal::r_address::clamp_to_edge,
        metal::mag_filter::linear,
        metal::min_filter::linear,
        metal::coord::normalized
    );
    const Basic v_3 = { position_4, varyings_4.uv, {}, varyings_4.color, varyings_4.texture, varyings_4.firmness };
    metal::float4 _e1 = basic(v_3, atlas, tex_sampler);
    return fs_basicOutput { _e1 };
}


struct fs_basic_bothInput {
    metal::float2 uv [[user(loc0), center_perspective]];
    metal::float4 color [[user(loc1), flat]];
    float texture [[user(loc2), flat]];
    float firmness [[user(loc3), flat]];
};
struct fs_basic_bothOutput {
    metal::float4 retained [[color(0)]];
    metal::float4 drawable [[color(1)]];
};
fragment fs_basic_bothOutput fs_basic_both(
  fs_basic_bothInput varyings_5 [[stage_in]]
, metal::float4 position_5 [[position]]
, metal::texture2d<float, metal::access::sample> atlas [[texture(0)]]
) {
    constexpr metal::sampler tex_sampler(
        metal::s_address::clamp_to_edge,
        metal::t_address::clamp_to_edge,
        metal::r_address::clamp_to_edge,
        metal::mag_filter::linear,
        metal::min_filter::linear,
        metal::coord::normalized
    );
    const Basic v_4 = { position_5, varyings_5.uv, {}, varyings_5.color, varyings_5.texture, varyings_5.firmness };
    metal::float4 _e1 = basic(v_4, atlas, tex_sampler);
    const auto _tmp = Both {_e1, _e1};
    return fs_basic_bothOutput { _tmp.retained, _tmp.drawable };
}
