// zgx entry points: fs_polyline=fs_polyline fs_polyline_both=fs_polyline_both vs=vs
// language: metal2.4
#include <metal_stdlib>
#include <simd/simd.h>

using metal::uint;

struct _mslBufferSizes {
    uint size2;
    uint size4;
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
typedef metal::float2 type_9[1];

float firmness(
    float options_y,
    metal::float3 text
) {
    bool local_1 = {};
    if (!((options_y < 1.1))) {
        local_1 = options_y > 1.5;
    } else {
        local_1 = true;
    }
    bool _e10 = local_1;
    if (_e10) {
        return 0.0;
    }
    return metal::saturate(metal::dot(text, metal::float3(0.2126, 0.7152, 0.0722)) * 2.0);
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
    metal::float2 p_1,
    constant metal::float4& viewport
) {
    if (b.z < 0.0) {
        return 1.0;
    }
    metal::float2 half_ = b.zw * 0.5;
    metal::float2 q = (p_1 - b.xy) - half_;
    float radius = (q.y < 0.0) ? ((q.x > 0.0) ? r.y : r.x) : ((q.x > 0.0) ? r.z : r.w);
    metal::float2 d_6 = (metal::abs(q) - half_) + metal::float2(radius);
    float sdf = (metal::length(metal::max(d_6, metal::float2 {})) + metal::min(metal::max(d_6.x, d_6.y), 0.0)) - radius;
    if (feather > 0.0) {
        float t = metal::saturate(-(sdf) / feather);
        return (t * t) * (3.0 - (2.0 * t));
    }
    float _e58 = viewport.z;
    return metal::saturate(0.5 - (sdf * _e58));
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
    bool local_2 = {};
    if (index < 0.5) {
        return premultiplied;
    }
    Region g = regions[naga_f2u32(index) - 1u];
    if (!((g.tint.x < 0.5))) {
        local_2 = premultiplied.w <= 0.0;
    } else {
        local_2 = true;
    }
    bool _e21 = local_2;
    if (_e21) {
        return premultiplied;
    }
    metal::float4 c = metal::float4(premultiplied.xyz / metal::float3(premultiplied.w), 1.0);
    metal::float3 rgb_1 = metal::saturate(metal::float3(metal::dot(g.color0_, c), metal::dot(g.color1_, c), metal::dot(g.color2_, c)));
    return metal::float4(rgb_1 * premultiplied.w, premultiplied.w);
}

float faded(
    metal::float4 b_1,
    metal::float4 f,
    metal::float2 p_2
) {
    metal::float4 t_1 = metal::saturate(metal::float4(p_2.y - b_1.y, b_1.z - p_2.x, b_1.w - p_2.y, p_2.x - b_1.x) / f);
    metal::float4 k_8 = metal::select(metal::float4(1.0), (t_1 * t_1) * (metal::float4(3.0) - (2.0 * t_1)), f > metal::float4 {});
    return ((k_8.x * k_8.y) * k_8.z) * k_8.w;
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
    metal::float2 p_11 = position_1 / metal::float2(_e10);
    float _e17 = rounded(g_1.round0_, g_1.radii0_, g_1.tint.y, p_11, viewport);
    float _e22 = rounded(g_1.round1_, g_1.radii1_, g_1.tint.z, p_11, viewport);
    k_1 = _e17 * _e22;
    float _e25 = k_1;
    float _e28 = faded(g_1.fade_box, g_1.fade, p_11);
    k_1 = _e25 * _e28;
    if (g_1.tint.w > 0.5) {
        Region o = regions[naga_f2u32(g_1.tint.w) - 1u];
        float _e42 = k_1;
        float _e45 = faded(o.fade_box, o.fade, p_11);
        k_1 = _e42 * _e45;
    }
    float _e47 = k_1;
    return _e47;
}

float shadow_outside(
    Out v_3,
    constant metal::float4& viewport
) {
    float spread = v_3.mask.y;
    metal::float4 box_2 = metal::float4((v_3.fade.xy - v_3.uv) + metal::float2(spread), v_3.fade.zw - metal::float2(2.0 * spread));
    metal::float4 radii = metal::select(metal::float4(v_3.shape.x), v_3.border - metal::float4(spread), v_3.border > metal::float4 {});
    float _e29 = rounded(box_2, radii, 0.0, v_3.point, viewport);
    return 1.0 - _e29;
}

float edge_blur(
    float d,
    float sigma
) {
    float x_4 = d / (sigma * 1.4142135);
    float x2_ = x_4 * x_4;
    float e_1 = metal::sign(x_4) * metal::sqrt(1.0 - metal::exp((-(x2_) * (1.2732395 + (0.147 * x2_))) / (1.0 + (0.147 * x2_))));
    return 0.5 - (0.5 * e_1);
}

metal::float2 centred(
    metal::float2 at,
    metal::float4 box,
    constant metal::float4& viewport
) {
    float _e9 = viewport.z;
    float _e20 = viewport.z;
    return (at - (metal::rint(((box.xy + (box.zw * 0.5)) * _e9) * 64.0) / metal::float2(64.0))) / metal::float2(_e20);
}

metal::float4 shade_texel(
    Out input,
    metal::float4 given,
    bool has_texel,
    bool tiles,
    constant metal::float4& viewport,
    metal::texture2d<float, metal::access::sample> atlas,
    device type_6 const& regions,
    metal::sampler tex_sampler,
    constant _mslBufferSizes& _buffer_sizes
) {
    Out v_4 = {};
    metal::float4 color = {};
    bool local_3 = {};
    bool local_4 = {};
    float corner = {};
    bool local_5 = {};
    bool local_6 = {};
    bool local_7 = {};
    bool local_8 = {};
    bool premultiplied_1 = false;
    metal::float3 rgb = metal::float3 {};
    float scale = 1.0;
    metal::float4 tex = {};
    v_4 = input;
    float _e7 = v_4.options.z;
    if (_e7 < 0.5) {
        metal::float4 _e12 = v_4.position;
        float _e16 = viewport.z;
        v_4.point = _e12.xy / metal::float2(_e16);
    }
    metal::float4 _e20 = v_4.color;
    color = _e20;
    float _e24 = v_4.options.z;
    if (_e24 < 0.5) {
        float _e31 = v_4.shape.w;
        if (!((_e31 > 0.5))) {
            float _e39 = v_4.shape.z;
            local_4 = _e39 > 0.0;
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
        metal::float4 _e47 = v_4.position;
        metal::float4 _e50 = v_4.fade;
        metal::float2 _e51 = centred(_e47.xy, _e50, viewport);
        bool right = _e51.x > 0.0;
        bool bottom = _e51.y > 0.0;
        float _e60 = v_4.shape.x;
        corner = _e60;
        float _e64 = v_4.options.w;
        if (_e64 > 0.5) {
            float _e69 = v_4.border.x;
            float _e72 = v_4.border.y;
            float _e76 = v_4.border.w;
            float _e79 = v_4.border.z;
            corner = bottom ? (right ? _e79 : _e76) : (right ? _e72 : _e69);
        }
        float _e82 = corner;
        float _e86 = v_4.fade.z;
        float _e89 = v_4.fade.w;
        float radius_1 = metal::clamp(_e82, 0.0, metal::min(_e86, _e89) * 0.5);
        metal::float4 _e96 = v_4.fade;
        metal::float2 q_1 = metal::abs(_e51) - ((_e96.zw * 0.5) - metal::float2(radius_1));
        if (tiles) {
            float _e107 = v_4.shape.y;
            local_5 = _e107 > 0.0;
        } else {
            local_5 = false;
        }
        bool _e111 = local_5;
        if (_e111) {
            float _e116 = v_4.shape.z;
            local_6 = _e116 > 0.0;
        } else {
            local_6 = false;
        }
        bool _e120 = local_6;
        if (_e120) {
            float _e125 = v_4.shape.w;
            local_7 = _e125 < 1.5;
        } else {
            local_7 = false;
        }
        bool _e129 = local_7;
        if (_e129) {
            float _e137 = v_4.shape.y;
            float _e144 = v_4.shape.z;
            float _e152 = v_4.shape.z;
            float _e160 = v_4.shape.y;
            metal::float4 _e164 = v_4.options;
            metal::float4 _e172 = atlas.sample(tex_sampler, (((metal::float2(static_cast<float>(right), static_cast<float>(bottom)) * (_e137 + 1.0)) + (metal::saturate((metal::float2(radius_1 + (4.0 * _e144)) - q_1) / metal::float2(radius_1 + (8.0 * _e152))) * _e160)) - _e164.xy) / static_cast<metal::float2>(metal::uint2(atlas.get_width(), atlas.get_height())), metal::level(0.0));
            float held = metal::dot(_e172.wy, metal::float2(0.99610895, 0.0038910506));
            float d_7 = (metal::length(metal::max(q_1, metal::float2 {})) + metal::min(metal::max(q_1.x, q_1.y), 0.0)) - radius_1;
            float _e189 = color.w;
            Out _e190 = v_4;
            float _e191 = shadow_outside(_e190, viewport);
            float _e194 = v_4.shape.z;
            float _e195 = edge_blur(d_7, _e194);
            float _e201 = v_4.options.w;
            color.w = _e189 * (_e191 * metal::saturate(held + ((_e201 > 1.5) ? 0.0 : (_e195 - 0.5))));
        } else {
            metal::float2 outside = metal::max(q_1, metal::float2 {});
            float reach_1 = metal::length(outside);
            float distance = (reach_1 + metal::min(metal::max(q_1.x, q_1.y), 0.0)) - radius_1;
            metal::float2 gradient = (reach_1 > 0.0) ? (outside / metal::float2(metal::max(reach_1, 0.00000000000000000001))) : ((q_1.x > q_1.y) ? metal::float2(1.0, 0.0) : metal::float2(0.0, 1.0));
            float _e238 = viewport.z;
            metal::float2 slope = gradient / metal::float2(_e238);
            float _e243 = v_4.shape.y;
            if (_e243 < 0.0) {
                float _e248 = v_4.shape.x;
                uint a_2 = naga_f2u32(_e248);
                float _e252 = v_4.shape.z;
                uint b_3 = naga_f2u32(_e252);
                metal::float4 sides = metal::float4(static_cast<float>(a_2 & 4095u), static_cast<float>(a_2 >> 12u), static_cast<float>(b_3 & 4095u), static_cast<float>(b_3 >> 12u)) / metal::float4(16.0);
                float across = right ? sides.y : sides.w;
                float down = bottom ? sides.z : sides.x;
                metal::float4 _e277 = v_4.fade;
                metal::float4 _e282 = v_4.fade;
                metal::float4 box_3 = metal::float4(_e277.xy + sides.wx, metal::max((_e282.zw - sides.wx) - sides.yz, metal::float2 {}));
                float inner_radius = metal::clamp(radius_1 - ((across + down) * 0.5), 0.0, metal::min(box_3.z, box_3.w) * 0.5);
                metal::float4 _e303 = v_4.position;
                metal::float2 _e305 = centred(_e303.xy, box_3, viewport);
                metal::float2 iq = metal::abs(_e305) - ((box_3.zw * 0.5) - metal::float2(inner_radius));
                float inside = (metal::length(metal::max(iq, metal::float2 {})) + metal::min(metal::max(iq.x, iq.y), 0.0)) - inner_radius;
                float aa = metal::length(slope);
                if (box_3.z > 0.0) {
                    local_8 = box_3.w > 0.0;
                } else {
                    local_8 = false;
                }
                bool _e338 = local_8;
                float hollow = _e338 ? metal::saturate(0.5 - (inside / aa)) : 0.0;
                float _e341 = color.w;
                color.w = _e341 * metal::max(metal::saturate(0.5 - (distance / aa)) - hollow, 0.0);
            } else {
                float _e352 = v_4.shape.z;
                if (_e352 > 0.0) {
                    float _e357 = v_4.shape.w;
                    if (_e357 < 1.5) {
                        float _e361 = color.w;
                        Out _e362 = v_4;
                        float _e363 = shadow_outside(_e362, viewport);
                        color.w = _e361 * _e363;
                    }
                    float _e366 = color.w;
                    float _e369 = v_4.shape.z;
                    float _e370 = edge_blur(distance, _e369);
                    color.w = _e366 * _e370;
                } else {
                    float dx = slope.x;
                    float dy = slope.y;
                    float _e383 = viewport.z;
                    float aa_1 = metal::max((radius_1 <= 0.0) ? metal::max(dx, dy) : metal::length(slope), metal::min(0.5, 1.0 / _e383));
                    float outer = metal::saturate(0.5 - (distance / aa_1));
                    float _e394 = v_4.shape.y;
                    float inner = metal::saturate(0.5 - ((distance + _e394) / aa_1));
                    float _e401 = v_4.border.w;
                    float ba = _e401 * (outer - inner);
                    float _e405 = color.w;
                    float fa = _e405 * (outer - ba);
                    float alpha = ba + fa;
                    metal::float4 _e411 = v_4.border;
                    metal::float4 _e414 = color;
                    metal::float3 rgb_2 = (alpha > 0.0) ? (((_e411.xyz * ba) + (_e414.xyz * fa)) / metal::float3(metal::max(alpha, 0.00001))) : metal::float3 {};
                    color = metal::float4(rgb_2, alpha);
                }
            }
        }
    }
    float _e434 = v_4.options.y;
    if (_e434 > 0.5) {
        tex = given;
        if (!(has_texel)) {
            metal::float2 _e442 = v_4.uv;
            metal::float4 _e444 = atlas.sample(tex_sampler, _e442, metal::bias(-0.5));
            tex = _e444;
        }
        float _e447 = v_4.options.y;
        if (_e447 > 1.5) {
            premultiplied_1 = true;
            metal::float4 _e451 = color;
            metal::float4 _e453 = tex;
            float _e457 = color.w;
            rgb = (_e451.xyz * _e453.xyz) * _e457;
            float _e461 = color.w;
            float _e463 = tex.w;
            color.w = _e461 * _e463;
        } else {
            metal::float4 _e465 = color;
            metal::float4 _e467 = tex;
            float _e471 = color.w;
            float _e473 = tex.w;
            float _e476 = v_4.options.y;
            metal::float4 _e477 = color;
            float _e479 = firmness(_e476, _e477.xyz);
            float _e480 = firm(_e473, _e479);
            color = metal::float4(_e465.xyz * _e467.xyz, _e471 * _e480);
        }
    }
    float _e485 = v_4.options.x;
    if (_e485 > 0.0) {
        metal::float2 _e489 = v_4.point;
        metal::float4 _e491 = v_4.fade;
        metal::float4 _e495 = v_4.fade;
        metal::float4 _e498 = v_4.fade;
        metal::float2 _e502 = v_4.point;
        metal::float2 distance_1 = metal::min(_e489 - _e491.xy, (_e495.xy + _e498.zw) - _e502);
        float _e510 = v_4.options.x;
        float f_1 = metal::saturate(metal::min(distance_1.x, distance_1.y) / _e510);
        float _e514 = color.w;
        color.w = _e514 * f_1;
        float _e516 = scale;
        scale = _e516 * f_1;
    }
    float _e520 = v_4.mask.x;
    if (_e520 > 0.5) {
        float _e525 = v_4.mask.x;
        metal::float4 _e527 = v_4.position;
        float _e529 = region(_e525, _e527.xy, viewport, regions, _buffer_sizes);
        float _e531 = color.w;
        color.w = _e531 * _e529;
        float _e533 = scale;
        scale = _e533 * _e529;
    }
    float _e537 = v_4.mask.x;
    metal::float4 _e538 = color;
    float _e541 = color.w;
    float _e544 = color.w;
    metal::float3 _e546 = rgb;
    float _e547 = scale;
    float _e550 = color.w;
    bool _e552 = premultiplied_1;
    metal::float4 _e554 = tinted(_e537, _e552 ? metal::float4(_e546 * _e547, _e550) : metal::float4(_e538.xyz * _e541, _e544), regions, _buffer_sizes);
    return _e554;
}

metal::float4 shade(
    Out input_1,
    constant metal::float4& viewport,
    metal::texture2d<float, metal::access::sample> atlas,
    device type_6 const& regions,
    metal::sampler tex_sampler,
    constant _mslBufferSizes& _buffer_sizes
) {
    metal::float4 _e4 = shade_texel(input_1, metal::float4 {}, false, true, viewport, atlas, regions, tex_sampler, _buffer_sizes);
    return _e4;
}

float zgx_distance(
    metal::float2 p_3,
    metal::float2 a_1,
    metal::float2 b_2
) {
    metal::float2 pa = p_3 - a_1;
    metal::float2 ba_1 = b_2 - a_1;
    return metal::length(pa - (ba_1 * metal::clamp(metal::dot(pa, ba_1) / metal::max(metal::dot(ba_1, ba_1), 0.000000000001), 0.0, 1.0)));
}

float zgx_join(
    float d_1,
    metal::float2 p_4,
    metal::float2 v_5,
    metal::float2 d0_,
    metal::float2 d1_,
    float h,
    float join,
    float limit
) {
    bool local_9 = {};
    bool local_10 = {};
    bool local_11 = {};
    bool local_12 = {};
    float turn = (d0_.x * d1_.y) - (d0_.y * d1_.x);
    if (!((join > 1.5))) {
        local_9 = metal::abs(turn) < 0.000001;
    } else {
        local_9 = true;
    }
    bool _e24 = local_9;
    if (_e24) {
        return d_1;
    }
    float side = (turn > 0.0) ? -1.0 : 1.0;
    metal::float2 n0_ = metal::float2(-(d0_.y), d0_.x) * side;
    metal::float2 n1_ = metal::float2(-(d1_.y), d1_.x) * side;
    metal::float2 m = metal::normalize(n0_ + n1_);
    float cos_half = metal::sqrt(metal::max((1.0 + metal::dot(n0_, n1_)) * 0.5, 0.0));
    metal::float2 q_2 = p_4 - v_5;
    if (join < 0.5) {
        local_10 = cos_half > 0.000001;
    } else {
        local_10 = false;
    }
    bool _e58 = local_10;
    if (_e58) {
        local_11 = (1.0 / cos_half) <= limit;
    } else {
        local_11 = false;
    }
    bool _e65 = local_11;
    if (_e65) {
        metal::float2 a_3 = v_5 + (n0_ * h);
        metal::float2 b_4 = v_5 + (n1_ * h);
        metal::float2 tip = v_5 + (m * (h / cos_half));
        float inside_1 = metal::max(metal::max(metal::dot(q_2, n0_) - h, metal::dot(q_2, n1_) - h), metal::max(-(metal::dot(q_2, d0_)), metal::dot(q_2, d1_)));
        float _e83 = zgx_distance(p_4, a_3, tip);
        float _e84 = zgx_distance(p_4, tip, b_4);
        float kite = (inside_1 <= 0.0) ? inside_1 : metal::min(_e83, _e84);
        return metal::min(d_1, kite);
    }
    if (!((metal::dot(q_2, d0_) < 0.0))) {
        local_12 = metal::dot(q_2, d1_) > 0.0;
    } else {
        local_12 = true;
    }
    bool _e100 = local_12;
    if (_e100) {
        return d_1;
    }
    return metal::max(d_1, metal::min(metal::dot(q_2, m) - (h * cos_half), (h + 1.0) - metal::length(q_2)));
}

float zgx_cap(
    float d_2,
    metal::float2 p_5,
    metal::float2 e,
    metal::float2 out,
    float h_1,
    float cap
) {
    metal::float2 q_3 = p_5 - e;
    float along_1 = metal::dot(q_3, out);
    if (cap < 0.5) {
        return metal::max(d_2, metal::min(along_1, (h_1 + 1.0) - metal::length(q_3)));
    }
    if (cap > 1.5) {
        return d_2;
    }
    metal::float2 box_4 = metal::abs(metal::float2(along_1 - (h_1 * 0.5), metal::dot(q_3, metal::float2(-(out.y), out.x)))) - metal::float2(h_1 * 0.5, h_1);
    return metal::min(d_2, metal::length(metal::max(box_4, metal::float2(0.0))) + metal::min(metal::max(box_4.x, box_4.y), 0.0));
}

uint naga_div(uint lhs, uint rhs) {
    return lhs / metal::select(rhs, 1u, rhs == 0u);
}

uint zgx_seek(
    uint first,
    uint count,
    float x,
    device type_9 const& points,
    constant _mslBufferSizes& _buffer_sizes
) {
    uint lo = 0u;
    uint hi = {};
    hi = count;
    uint2 loop_bound = uint2(4294967295u);
    while(true) {
        if (metal::all(loop_bound == uint2(0u))) { break; }
        loop_bound -= uint2(loop_bound.y == 0u, 1u);
        uint _e6 = lo;
        uint _e7 = hi;
        if (_e6 >= _e7) {
            break;
        }
        uint _e9 = lo;
        uint _e10 = hi;
        uint mid = naga_div(_e9 + _e10, 2u);
        float _e18 = points[first + mid].x;
        if (_e18 < x) {
            lo = mid + 1u;
        } else {
            hi = mid;
        }
    }
    uint _e22 = lo;
    return _e22;
}

float zgx_round_box(
    metal::float2 p_6,
    metal::float4 box_1,
    metal::float4 corners
) {
    metal::float2 q0_ = p_6 - (box_1.xy + (box_1.zw * 0.5));
    float r_1 = (q0_.y < 0.0) ? ((q0_.x > 0.0) ? corners.y : corners.x) : ((q0_.x > 0.0) ? corners.z : corners.w);
    metal::float2 q_4 = (metal::abs(q0_) - (box_1.zw * 0.5)) + metal::float2(r_1);
    return (metal::length(metal::max(q_4, metal::float2(0.0))) + metal::min(metal::max(q_4.x, q_4.y), 0.0)) - r_1;
}

float zgx_erf(
    float x_1
) {
    float x2_1 = x_1 * x_1;
    return metal::sign(x_1) * metal::sqrt(1.0 - metal::exp((-(x2_1) * (1.2732395 + (0.147 * x2_1))) / (1.0 + (0.147 * x2_1))));
}

float zgx_span(
    float p_7,
    float lo_1,
    float hi_1,
    float k_2
) {
    float _e7 = zgx_erf((hi_1 - p_7) * k_2);
    float _e10 = zgx_erf((lo_1 - p_7) * k_2);
    return 0.5 * (_e7 - _e10);
}

float zgx_band(
    metal::float2 p_8,
    metal::float4 hole,
    bool top,
    metal::float2 corners_1,
    float k_3
) {
    float covered = 0.0;
    uint i_1 = 0u;
    float radius_2 = metal::max(corners_1.x, corners_1.y);
    if (radius_2 <= 0.0) {
        return 0.0;
    }
    float edge = top ? hole.y : (hole.y + hole.w);
    float reach_2 = 2.1213202 / k_3;
    float near = metal::clamp(top ? ((p_8.y - reach_2) - edge) : ((edge - p_8.y) - reach_2), 0.0, radius_2);
    float far = metal::clamp(top ? ((p_8.y + reach_2) - edge) : ((edge - p_8.y) + reach_2), 0.0, radius_2);
    if (far <= near) {
        return 0.0;
    }
    float first_4 = metal::acos(1.0 - (near / radius_2));
    float step_1 = (metal::acos(1.0 - (far / radius_2)) - first_4) / 8.0;
    uint2 loop_bound_1 = uint2(4294967295u);
    bool loop_init = true;
    while(true) {
        if (metal::all(loop_bound_1 == uint2(0u))) { break; }
        loop_bound_1 -= uint2(loop_bound_1.y == 0u, 1u);
        if (!loop_init) {
            uint _e104 = i_1;
            i_1 = _e104 + 1u;
        }
        loop_init = false;
        uint _e53 = i_1;
        if (_e53 < 8u) {
        } else {
            break;
        }
        {
            uint _e56 = i_1;
            float angle = first_4 + ((static_cast<float>(_e56) + 0.5) * step_1);
            float in_from_edge = radius_2 * (1.0 - metal::cos(angle));
            metal::float2 into = metal::max(corners_1 - metal::float2(in_from_edge), metal::float2(0.0));
            metal::float2 cut = corners_1 - metal::sqrt(metal::max((corners_1 * corners_1) - (into * into), metal::float2(0.0)));
            float t_2 = ((top ? (edge + in_from_edge) : (edge - in_from_edge)) - p_8.y) * k_3;
            float _e85 = covered;
            float _e100 = zgx_span(p_8.x, hole.x + cut.x, (hole.x + hole.z) - cut.y, k_3);
            covered = _e85 + ((metal::exp(-(t_2) * t_2) * metal::sin(angle)) * _e100);
        }
    }
    float _e106 = covered;
    return (((_e106 * radius_2) * step_1) * k_3) * 0.56418955;
}

metal::float4 zgx_inset(
    Out v_6,
    constant metal::float4& viewport,
    device type_6 const& regions,
    device type_9 const& points,
    constant _mslBufferSizes& _buffer_sizes
) {
    float covered_1 = {};
    metal::float4 color_1 = {};
    float _e5 = viewport.z;
    metal::float2 p_12 = v_6.position.xy / metal::float2(_e5);
    uint first_5 = naga_f2u32(v_6.mask.y) - 1u;
    metal::float2 offset = points[first_5];
    float sigma_1 = points[first_5 + 1u].x;
    float spread_1 = points[first_5 + 1u].y;
    metal::float4 hole_1 = metal::float4((v_6.fade.xy + offset) + metal::float2(spread_1), metal::max(v_6.fade.zw - metal::float2(spread_1 * 2.0), metal::float2(0.0)));
    metal::float4 r_2 = metal::min(metal::max(v_6.border - metal::float4(spread_1), metal::float4(0.0)), metal::float4(metal::min(hole_1.z, hole_1.w) * 0.5));
    float k_9 = 1.0 / (metal::max(sigma_1, 0.0001) * 1.4142135);
    float a_4 = hole_1.y + metal::max(r_2.x, r_2.y);
    float b_5 = (hole_1.y + hole_1.w) - metal::max(r_2.z, r_2.w);
    float _e80 = zgx_span(p_12.x, hole_1.x, hole_1.x + hole_1.z, k_9);
    float _e82 = zgx_span(p_12.y, a_4, b_5, k_9);
    covered_1 = (b_5 > a_4) ? (_e80 * _e82) : 0.0;
    float _e87 = covered_1;
    float _e90 = zgx_band(p_12, hole_1, true, r_2.xy, k_9);
    covered_1 = _e87 + _e90;
    float _e92 = covered_1;
    float _e95 = zgx_band(p_12, hole_1, false, r_2.wz, k_9);
    covered_1 = _e92 + _e95;
    float _e100 = viewport.z;
    float aa_2 = metal::max(1.0 / _e100, 0.5);
    float _e107 = zgx_round_box(p_12, v_6.fade, v_6.border);
    float cover = metal::clamp(0.5 - (_e107 / aa_2), 0.0, 1.0);
    float _e122 = covered_1;
    color_1 = (metal::float4(v_6.color.xyz * v_6.color.w, v_6.color.w) * metal::clamp(1.0 - _e122, 0.0, 1.0)) * cover;
    if (v_6.mask.x > 0.5) {
        metal::float4 _e134 = color_1;
        float _e139 = region(v_6.mask.x, v_6.position.xy, viewport, regions, _buffer_sizes);
        color_1 = _e134 * _e139;
    }
    metal::float4 _e143 = color_1;
    metal::float4 _e144 = tinted(v_6.mask.x, _e143, regions, _buffer_sizes);
    return _e144;
}

uint zgx_area_seek(
    uint first_1,
    uint count_1,
    float x_2,
    device type_9 const& points,
    constant _mslBufferSizes& _buffer_sizes
) {
    uint lo_2 = 0u;
    uint hi_2 = {};
    uint step = 0u;
    hi_2 = count_1;
    uint _e7 = metal::max(count_1, 1u);
    uint steps = metal::select(31 - metal::clz(_e7), uint(-1), _e7 == 0 || _e7 == -1) + 1u;
    uint2 loop_bound_2 = uint2(4294967295u);
    bool loop_init_1 = true;
    while(true) {
        if (metal::all(loop_bound_2 == uint2(0u))) { break; }
        loop_bound_2 -= uint2(loop_bound_2.y == 0u, 1u);
        if (!loop_init_1) {
            uint _e32 = step;
            step = _e32 + 1u;
        }
        loop_init_1 = false;
        uint _e13 = step;
        if (_e13 < steps) {
        } else {
            break;
        }
        {
            uint _e15 = lo_2;
            uint _e16 = hi_2;
            if (_e15 < _e16) {
                uint _e18 = lo_2;
                uint _e19 = hi_2;
                uint mid_1 = naga_div(_e18 + _e19, 2u);
                float _e27 = points[first_1 + mid_1].x;
                if (_e27 < x_2) {
                    lo_2 = mid_1 + 1u;
                } else {
                    hi_2 = mid_1;
                }
            }
        }
    }
    uint _e34 = lo_2;
    return _e34;
}

float zgx_chain_near(
    uint first_2,
    uint count_2,
    metal::float2 p_9,
    float reach,
    device type_9 const& points,
    constant _mslBufferSizes& _buffer_sizes
) {
    float d_3 = 1000000000.0;
    uint k_4 = {};
    uint _e6 = zgx_area_seek(first_2, count_2, p_9.x - reach, points, _buffer_sizes);
    uint lo_3 = (_e6 == 0u) ? 0u : (_e6 - 1u);
    uint _e17 = zgx_area_seek(first_2, count_2, (p_9.x + reach) + 0.001, points, _buffer_sizes);
    uint hi_3 = metal::min(metal::min(_e17, count_2 - 1u), lo_3 + 32u);
    k_4 = lo_3;
    uint2 loop_bound_3 = uint2(4294967295u);
    bool loop_init_2 = true;
    while(true) {
        if (metal::all(loop_bound_3 == uint2(0u))) { break; }
        loop_bound_3 -= uint2(loop_bound_3.y == 0u, 1u);
        if (!loop_init_2) {
            uint _e45 = k_4;
            k_4 = _e45 + 1u;
        }
        loop_init_2 = false;
        uint _e27 = k_4;
        if (_e27 < hi_3) {
        } else {
            break;
        }
        {
            float _e29 = d_3;
            uint _e31 = k_4;
            metal::float2 _e34 = points[first_2 + _e31];
            uint _e36 = k_4;
            metal::float2 _e41 = points[(first_2 + _e36) + 1u];
            float _e42 = zgx_distance(p_9, _e34, _e41);
            d_3 = metal::min(_e29, _e42);
        }
    }
    float _e47 = d_3;
    return _e47;
}

float zgx_chain_y(
    uint first_3,
    uint count_3,
    float x_3,
    device type_9 const& points,
    constant _mslBufferSizes& _buffer_sizes
) {
    uint _e3 = zgx_area_seek(first_3, count_3, x_3, points, _buffer_sizes);
    if (_e3 == 0u) {
        float _e9 = points[first_3].y;
        return _e9;
    }
    if (_e3 >= count_3) {
        float _e17 = points[(first_3 + count_3) - 1u].y;
        return _e17;
    }
    metal::float2 a_5 = points[(first_3 + _e3) - 1u];
    metal::float2 b_6 = points[first_3 + _e3];
    float w_1 = b_6.x - a_5.x;
    return a_5.y + ((b_6.y - a_5.y) * ((w_1 <= 0.0) ? 1.0 : ((x_3 - a_5.x) / w_1)));
}

metal::float4 zgx_gradient(
    Out v_7,
    metal::float2 p_10,
    uint at_1,
    uint count_4,
    device type_9 const& points,
    constant _mslBufferSizes& _buffer_sizes
) {
    metal::float4 color_2 = {};
    float last = {};
    uint k_5 = 1u;
    float t_3 = metal::clamp(metal::dot(p_10 - v_7.border.xy, v_7.border.zw) / metal::dot(v_7.border.zw, v_7.border.zw), 0.0, 1.0);
    metal::float2 start = points[at_1];
    metal::float2 _e27 = points[at_1 + 1u];
    float _e33 = points[at_1 + 2u].x;
    color_2 = metal::float4(start.y, _e27, _e33);
    last = start.x;
    uint2 loop_bound_4 = uint2(4294967295u);
    bool loop_init_3 = true;
    while(true) {
        if (metal::all(loop_bound_4 == uint2(0u))) { break; }
        loop_bound_4 -= uint2(loop_bound_4.y == 0u, 1u);
        if (!loop_init_3) {
            uint _e80 = k_5;
            k_5 = _e80 + 1u;
        }
        loop_init_3 = false;
        uint _e40 = k_5;
        if (_e40 < count_4) {
        } else {
            break;
        }
        {
            uint _e42 = k_5;
            uint s = at_1 + (_e42 * 3u);
            metal::float2 stop = points[s];
            metal::float2 _e54 = points[s + 1u];
            float _e60 = points[s + 2u].x;
            metal::float4 next = metal::float4(stop.y, _e54, _e60);
            float _e63 = last;
            float width = stop.x - _e63;
            metal::float4 _e65 = color_2;
            float _e66 = last;
            color_2 = metal::mix(_e65, next, (width <= 0.0) ? metal::step(stop.x, t_3) : metal::clamp((t_3 - _e66) / width, 0.0, 1.0));
            last = stop.x;
        }
    }
    metal::float4 _e82 = color_2;
    return _e82;
}

metal::float4 zgx_area(
    Out v_8,
    constant metal::float4& viewport,
    device type_6 const& regions,
    device type_9 const& points,
    constant _mslBufferSizes& _buffer_sizes
) {
    float d_4 = {};
    bool local_13 = {};
    bool local_14 = {};
    bool local_15 = {};
    metal::float4 color_3 = {};
    float _e5 = viewport.z;
    metal::float2 p_13 = v_8.position.xy / metal::float2(_e5);
    uint first_6 = naga_f2u32(v_8.mask.y) - 1u;
    uint top_1 = naga_f2u32(v_8.mask.z);
    uint second = first_6 + top_1;
    uint bottom_1 = naga_f2u32(v_8.shape.y);
    uint stops = naga_f2u32(v_8.shape.z);
    float _e26 = viewport.z;
    float aa_3 = metal::max(1.0 / _e26, 0.5);
    float reach_3 = aa_3 + 1.0;
    float _e32 = zgx_chain_near(first_6, top_1, p_13, reach_3, points, _buffer_sizes);
    float _e33 = zgx_chain_near(second, bottom_1, p_13, reach_3, points, _buffer_sizes);
    d_4 = metal::min(_e32, _e33);
    float _e36 = d_4;
    metal::float2 _e39 = points[first_6];
    metal::float2 _e42 = points[second];
    float _e43 = zgx_distance(p_13, _e39, _e42);
    d_4 = metal::min(_e36, _e43);
    float _e45 = d_4;
    metal::float2 _e51 = points[(first_6 + top_1) - 1u];
    metal::float2 _e57 = points[(second + bottom_1) - 1u];
    float _e58 = zgx_distance(p_13, _e51, _e57);
    d_4 = metal::min(_e45, _e58);
    float _e61 = zgx_chain_y(first_6, top_1, p_13.x, points, _buffer_sizes);
    float _e63 = zgx_chain_y(second, bottom_1, p_13.x, points, _buffer_sizes);
    float _e68 = points[first_6].x;
    if (p_13.x >= _e68) {
        float _e79 = points[(first_6 + top_1) - 1u].x;
        local_13 = p_13.x <= _e79;
    } else {
        local_13 = false;
    }
    bool _e82 = local_13;
    if (_e82) {
        local_14 = p_13.y >= metal::min(_e61, _e63);
    } else {
        local_14 = false;
    }
    bool _e89 = local_14;
    if (_e89) {
        local_15 = p_13.y <= metal::max(_e61, _e63);
    } else {
        local_15 = false;
    }
    bool inside_2 = local_15;
    float _e98 = d_4;
    float _e99 = d_4;
    float coverage = metal::clamp(0.5 - ((inside_2 ? -(_e99) : _e98) / aa_3), 0.0, 1.0);
    color_3 = metal::float4(v_8.color.xyz * v_8.color.w, v_8.color.w);
    if (stops > 0u) {
        metal::float4 _e119 = zgx_gradient(v_8, p_13, second + bottom_1, stops, points, _buffer_sizes);
        color_3 = _e119;
    }
    metal::float4 _e120 = color_3;
    color_3 = _e120 * coverage;
    if (v_8.mask.x > 0.5) {
        metal::float4 _e126 = color_3;
        float _e131 = region(v_8.mask.x, v_8.position.xy, viewport, regions, _buffer_sizes);
        color_3 = _e126 * _e131;
    }
    metal::float4 _e135 = color_3;
    metal::float4 _e136 = tinted(v_8.mask.x, _e135, regions, _buffer_sizes);
    return _e136;
}

metal::float4 zgx_polyline(
    Out input_2,
    constant metal::float4& viewport,
    device type_6 const& regions,
    device type_9 const& points,
    constant _mslBufferSizes& _buffer_sizes
) {
    float d_5 = 1000000000.0;
    uint k_6 = {};
    uint k_7 = {};
    metal::float4 color_4 = {};
    if (input_2.shape.x > 1.5) {
        metal::float4 _e5 = zgx_inset(input_2, viewport, regions, points, _buffer_sizes);
        return _e5;
    }
    if (input_2.shape.x > 0.5) {
        metal::float4 _e10 = zgx_area(input_2, viewport, regions, points, _buffer_sizes);
        return _e10;
    }
    float _e15 = viewport.z;
    metal::float2 p_14 = input_2.position.xy / metal::float2(_e15);
    uint first_7 = naga_f2u32(input_2.mask.y) - 1u;
    uint count_5 = naga_f2u32(input_2.mask.z);
    float h_2 = input_2.border.x;
    float cap_1 = input_2.border.y;
    float join_1 = input_2.border.z;
    float limit_1 = input_2.border.w;
    float reach_4 = (h_2 * metal::max(limit_1, 1.42)) + 1.0;
    uint _e41 = zgx_seek(first_7, count_5, p_14.x - reach_4, points, _buffer_sizes);
    uint lo_4 = (_e41 == 0u) ? 0u : (_e41 - 1u);
    uint _e52 = zgx_seek(first_7, count_5, (p_14.x + reach_4) + 0.001, points, _buffer_sizes);
    uint hi_4 = metal::min(metal::min(_e52, count_5 - 1u), lo_4 + 32u);
    k_6 = lo_4;
    uint2 loop_bound_5 = uint2(4294967295u);
    bool loop_init_4 = true;
    while(true) {
        if (metal::all(loop_bound_5 == uint2(0u))) { break; }
        loop_bound_5 -= uint2(loop_bound_5.y == 0u, 1u);
        if (!loop_init_4) {
            uint _e80 = k_6;
            k_6 = _e80 + 1u;
        }
        loop_init_4 = false;
        uint _e62 = k_6;
        if (_e62 < hi_4) {
        } else {
            break;
        }
        {
            float _e64 = d_5;
            uint _e66 = k_6;
            metal::float2 _e69 = points[first_7 + _e66];
            uint _e71 = k_6;
            metal::float2 _e76 = points[(first_7 + _e71) + 1u];
            float _e77 = zgx_distance(p_14, _e69, _e76);
            d_5 = metal::min(_e64, _e77);
        }
    }
    float _e82 = d_5;
    d_5 = _e82 - h_2;
    if (join_1 < 1.5) {
        k_7 = metal::max(lo_4, 1u);
        uint2 loop_bound_6 = uint2(4294967295u);
        bool loop_init_5 = true;
        while(true) {
            if (metal::all(loop_bound_6 == uint2(0u))) { break; }
            loop_bound_6 -= uint2(loop_bound_6.y == 0u, 1u);
            if (!loop_init_5) {
                uint _e117 = k_7;
                k_7 = _e117 + 1u;
            }
            loop_init_5 = false;
            uint _e89 = k_7;
            if (_e89 < hi_4) {
            } else {
                break;
            }
            {
                uint _e92 = k_7;
                metal::float2 a_6 = points[(first_7 + _e92) - 1u];
                uint _e99 = k_7;
                metal::float2 b_7 = points[first_7 + _e99];
                uint _e104 = k_7;
                metal::float2 c_1 = points[(first_7 + _e104) + 1u];
                float _e110 = d_5;
                float _e115 = zgx_join(_e110, p_14, b_7, metal::normalize(b_7 - a_6), metal::normalize(c_1 - b_7), h_2, join_1, limit_1);
                d_5 = _e115;
            }
        }
    }
    if (cap_1 < 1.5) {
        if (lo_4 == 0u) {
            float _e123 = d_5;
            metal::float2 _e126 = points[first_7];
            metal::float2 _e129 = points[first_7];
            metal::float2 _e134 = points[first_7 + 1u];
            float _e137 = zgx_cap(_e123, p_14, _e126, metal::normalize(_e129 - _e134), h_2, cap_1);
            d_5 = _e137;
        }
        if (hi_4 == (count_5 - 1u)) {
            metal::float2 e_2 = points[(first_7 + count_5) - 1u];
            float _e147 = d_5;
            metal::float2 _e153 = points[(first_7 + count_5) - 2u];
            float _e156 = zgx_cap(_e147, p_14, e_2, metal::normalize(e_2 - _e153), h_2, cap_1);
            d_5 = _e156;
        }
    }
    float _e160 = viewport.z;
    float aa_4 = metal::max(1.0 / _e160, 0.5);
    color_4 = input_2.color;
    float _e167 = color_4.w;
    float _e169 = d_5;
    color_4.w = _e167 * metal::clamp(0.5 - (_e169 / aa_4), 0.0, 1.0);
    if (input_2.mask.x > 0.5) {
        float _e181 = color_4.w;
        float _e186 = region(input_2.mask.x, input_2.position.xy, viewport, regions, _buffer_sizes);
        color_4.w = _e181 * _e186;
    }
    metal::float4 _e190 = color_4;
    float _e193 = color_4.w;
    float _e196 = color_4.w;
    metal::float4 _e198 = tinted(input_2.mask.x, metal::float4(_e190.xyz * _e193, _e196), regions, _buffer_sizes);
    return _e198;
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
    metal::float2 p = {};
    metal::float2 along = {};
    bool local = {};
    metal::float2 position = {};
    float w = 1.0;
    metal::float2 corner_1 = metal::float2(static_cast<float>(i & 1u), static_cast<float>(i >> 1u));
    p = v.rect.xy + (corner_1 * v.rect.zw);
    along = corner_1;
    if (v.options.z < 0.5) {
        local = v.shape.w > 0.5;
    } else {
        local = false;
    }
    bool _e28 = local;
    if (_e28) {
        float s_1 = viewport.z;
        metal::float2 _e32 = p;
        metal::float2 _e33 = p;
        metal::float2 _e41 = p;
        metal::float2 _e49 = p;
        metal::float2 _e57 = p;
        metal::float2 out_1 = metal::select(metal::select(_e32, metal::ceil((_e33 * s_1) - metal::float2(0.001)) / metal::float2(s_1), _e41 == (v.fade.xy + v.fade.zw)), metal::floor((_e49 * s_1) + metal::float2(0.001)) / metal::float2(s_1), _e57 == v.fade.xy);
        metal::float2 _e68 = p;
        along = metal::select(corner_1, (out_1 - v.rect.xy) / v.rect.zw, out_1 != _e68);
        p = out_1;
    }
    metal::float2 _e71 = p;
    position = _e71;
    if (v.options.z > 0.5) {
        metal::float2 _e79 = p;
        metal::float2 _e86 = p;
        position = metal::float2(metal::dot(v.shape.xy, _e79) + v.border.x, metal::dot(v.shape.zw, _e86) + v.border.y);
    }
    if (v.options.z > 1.5) {
        metal::float2 _e100 = p;
        w = metal::max(metal::dot(v.border.zw, _e100) + 1.0, 0.0001);
    }
    float _e107 = position.x;
    float _e110 = viewport.x;
    float _e114 = w;
    float _e116 = w;
    float _e118 = position.y;
    float _e121 = viewport.y;
    float _e127 = w;
    metal::float2 _e131 = along;
    metal::float2 _e137 = p;
    const auto _tmp = Out {metal::float4(((_e107 / _e110) * 2.0) - _e114, _e116 - ((_e118 / _e121) * 2.0), 0.0, _e127), v.uv.xy + (_e131 * v.uv.zw), {}, v.color, _e137, {}, v.fade, v.options, v.shape, v.border, v.mask};
    return vsOutput { _tmp.position, _tmp.uv, _tmp.color, _tmp.point, _tmp.fade, _tmp.options, _tmp.shape, _tmp.border, _tmp.mask };
}


struct fs_polylineInput {
    metal::float2 uv [[user(loc0), center_perspective]];
    metal::float4 color [[user(loc1), flat]];
    metal::float2 point [[user(loc2), center_perspective]];
    metal::float4 fade [[user(loc3), flat]];
    metal::float4 options [[user(loc4), flat]];
    metal::float4 shape [[user(loc5), flat]];
    metal::float4 border [[user(loc6), flat]];
    metal::float4 mask [[user(loc7), flat]];
};
struct fs_polylineOutput {
    metal::float4 member_1 [[color(0)]];
};
fragment fs_polylineOutput fs_polyline(
  fs_polylineInput varyings_1 [[stage_in]]
, metal::float4 position_2 [[position]]
, constant metal::float4& viewport [[buffer(0)]]
, device type_6 const& regions [[buffer(2)]]
, device type_9 const& points [[buffer(4)]]
, constant _mslBufferSizes& _buffer_sizes [[buffer(3)]]
) {
    const Out v_1 = { position_2, varyings_1.uv, {}, varyings_1.color, varyings_1.point, {}, varyings_1.fade, varyings_1.options, varyings_1.shape, varyings_1.border, varyings_1.mask };
    metal::float4 _e1 = zgx_polyline(v_1, viewport, regions, points, _buffer_sizes);
    return fs_polylineOutput { _e1 };
}


struct fs_polyline_bothInput {
    metal::float2 uv [[user(loc0), center_perspective]];
    metal::float4 color [[user(loc1), flat]];
    metal::float2 point [[user(loc2), center_perspective]];
    metal::float4 fade [[user(loc3), flat]];
    metal::float4 options [[user(loc4), flat]];
    metal::float4 shape [[user(loc5), flat]];
    metal::float4 border [[user(loc6), flat]];
    metal::float4 mask [[user(loc7), flat]];
};
struct fs_polyline_bothOutput {
    metal::float4 retained [[color(0)]];
    metal::float4 drawable [[color(1)]];
};
fragment fs_polyline_bothOutput fs_polyline_both(
  fs_polyline_bothInput varyings_2 [[stage_in]]
, metal::float4 position_3 [[position]]
, constant metal::float4& viewport [[buffer(0)]]
, device type_6 const& regions [[buffer(2)]]
, device type_9 const& points [[buffer(4)]]
, constant _mslBufferSizes& _buffer_sizes [[buffer(3)]]
) {
    const Out v_2 = { position_3, varyings_2.uv, {}, varyings_2.color, varyings_2.point, {}, varyings_2.fade, varyings_2.options, varyings_2.shape, varyings_2.border, varyings_2.mask };
    metal::float4 _e1 = zgx_polyline(v_2, viewport, regions, points, _buffer_sizes);
    const auto _tmp = Both {_e1, _e1};
    return fs_polyline_bothOutput { _tmp.retained, _tmp.drawable };
}
