// zgx entry points: fs=fs fs_basic=fs_basic fs_basic_both=fs_basic_both fs_both=fs_both fs_plain=fs_plain vs=vs vs_basic=vs_basic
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
    metal::float2 d_1 = (metal::abs(q) - half_) + metal::float2(radius);
    float sdf = (metal::length(metal::max(d_1, metal::float2 {})) + metal::min(metal::max(d_1.x, d_1.y), 0.0)) - radius;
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
    metal::float4 k_2 = metal::select(metal::float4(1.0), (t_1 * t_1) * (metal::float4(3.0) - (2.0 * t_1)), f > metal::float4 {});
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
    metal::float2 p_3 = position_1 / metal::float2(_e10);
    float _e17 = rounded(g_1.round0_, g_1.radii0_, g_1.tint.y, p_3, viewport);
    float _e22 = rounded(g_1.round1_, g_1.radii1_, g_1.tint.z, p_3, viewport);
    k_1 = _e17 * _e22;
    float _e25 = k_1;
    float _e28 = faded(g_1.fade_box, g_1.fade, p_3);
    k_1 = _e25 * _e28;
    if (g_1.tint.w > 0.5) {
        Region o_1 = regions[naga_f2u32(g_1.tint.w) - 1u];
        float _e42 = k_1;
        float _e45 = faded(o_1.fade_box, o_1.fade, p_3);
        k_1 = _e42 * _e45;
    }
    float _e47 = k_1;
    return _e47;
}

float shadow_outside(
    Out v_6,
    constant metal::float4& viewport
) {
    float spread = v_6.mask.y;
    metal::float4 box_1 = metal::float4((v_6.fade.xy - v_6.uv) + metal::float2(spread), v_6.fade.zw - metal::float2(2.0 * spread));
    metal::float4 radii = metal::select(metal::float4(v_6.shape.x), v_6.border - metal::float4(spread), v_6.border > metal::float4 {});
    float _e29 = rounded(box_1, radii, 0.0, v_6.point, viewport);
    return 1.0 - _e29;
}

float edge_blur(
    float d,
    float sigma
) {
    float x = d / (sigma * 1.4142135);
    float x2_ = x * x;
    float e = metal::sign(x) * metal::sqrt(1.0 - metal::exp((-(x2_) * (1.2732395 + (0.147 * x2_))) / (1.0 + (0.147 * x2_))));
    return 0.5 - (0.5 * e);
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
    Out v_7 = {};
    metal::float4 color_1 = {};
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
    v_7 = input;
    float _e7 = v_7.options.z;
    if (_e7 < 0.5) {
        metal::float4 _e12 = v_7.position;
        float _e16 = viewport.z;
        v_7.point = _e12.xy / metal::float2(_e16);
    }
    metal::float4 _e20 = v_7.color;
    color_1 = _e20;
    float _e24 = v_7.options.z;
    if (_e24 < 0.5) {
        float _e31 = v_7.shape.w;
        if (!((_e31 > 0.5))) {
            float _e39 = v_7.shape.z;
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
        metal::float4 _e47 = v_7.position;
        metal::float4 _e50 = v_7.fade;
        metal::float2 _e51 = centred(_e47.xy, _e50, viewport);
        bool right = _e51.x > 0.0;
        bool bottom = _e51.y > 0.0;
        float _e60 = v_7.shape.x;
        corner = _e60;
        float _e64 = v_7.options.w;
        if (_e64 > 0.5) {
            float _e69 = v_7.border.x;
            float _e72 = v_7.border.y;
            float _e76 = v_7.border.w;
            float _e79 = v_7.border.z;
            corner = bottom ? (right ? _e79 : _e76) : (right ? _e72 : _e69);
        }
        float _e82 = corner;
        float _e86 = v_7.fade.z;
        float _e89 = v_7.fade.w;
        float radius_1 = metal::clamp(_e82, 0.0, metal::min(_e86, _e89) * 0.5);
        metal::float4 _e96 = v_7.fade;
        metal::float2 q_1 = metal::abs(_e51) - ((_e96.zw * 0.5) - metal::float2(radius_1));
        if (tiles) {
            float _e107 = v_7.shape.y;
            local_5 = _e107 > 0.0;
        } else {
            local_5 = false;
        }
        bool _e111 = local_5;
        if (_e111) {
            float _e116 = v_7.shape.z;
            local_6 = _e116 > 0.0;
        } else {
            local_6 = false;
        }
        bool _e120 = local_6;
        if (_e120) {
            float _e125 = v_7.shape.w;
            local_7 = _e125 < 1.5;
        } else {
            local_7 = false;
        }
        bool _e129 = local_7;
        if (_e129) {
            float _e137 = v_7.shape.y;
            float _e144 = v_7.shape.z;
            float _e152 = v_7.shape.z;
            float _e160 = v_7.shape.y;
            metal::float4 _e164 = v_7.options;
            metal::float4 _e172 = atlas.sample(tex_sampler, (((metal::float2(static_cast<float>(right), static_cast<float>(bottom)) * (_e137 + 1.0)) + (metal::saturate((metal::float2(radius_1 + (4.0 * _e144)) - q_1) / metal::float2(radius_1 + (8.0 * _e152))) * _e160)) - _e164.xy) / static_cast<metal::float2>(metal::uint2(atlas.get_width(), atlas.get_height())), metal::level(0.0));
            float held = metal::dot(_e172.wy, metal::float2(0.99610895, 0.0038910506));
            float d_2 = (metal::length(metal::max(q_1, metal::float2 {})) + metal::min(metal::max(q_1.x, q_1.y), 0.0)) - radius_1;
            float _e189 = color_1.w;
            Out _e190 = v_7;
            float _e191 = shadow_outside(_e190, viewport);
            float _e194 = v_7.shape.z;
            float _e195 = edge_blur(d_2, _e194);
            float _e201 = v_7.options.w;
            color_1.w = _e189 * (_e191 * metal::saturate(held + ((_e201 > 1.5) ? 0.0 : (_e195 - 0.5))));
        } else {
            metal::float2 outside = metal::max(q_1, metal::float2 {});
            float reach = metal::length(outside);
            float distance = (reach + metal::min(metal::max(q_1.x, q_1.y), 0.0)) - radius_1;
            metal::float2 gradient = (reach > 0.0) ? (outside / metal::float2(metal::max(reach, 0.00000000000000000001))) : ((q_1.x > q_1.y) ? metal::float2(1.0, 0.0) : metal::float2(0.0, 1.0));
            float _e238 = viewport.z;
            metal::float2 slope = gradient / metal::float2(_e238);
            float _e243 = v_7.shape.y;
            if (_e243 < 0.0) {
                float _e248 = v_7.shape.x;
                uint a_1 = naga_f2u32(_e248);
                float _e252 = v_7.shape.z;
                uint b_2 = naga_f2u32(_e252);
                metal::float4 sides = metal::float4(static_cast<float>(a_1 & 4095u), static_cast<float>(a_1 >> 12u), static_cast<float>(b_2 & 4095u), static_cast<float>(b_2 >> 12u)) / metal::float4(16.0);
                float across = right ? sides.y : sides.w;
                float down = bottom ? sides.z : sides.x;
                metal::float4 _e277 = v_7.fade;
                metal::float4 _e282 = v_7.fade;
                metal::float4 box_2 = metal::float4(_e277.xy + sides.wx, metal::max((_e282.zw - sides.wx) - sides.yz, metal::float2 {}));
                float inner_radius = metal::clamp(radius_1 - ((across + down) * 0.5), 0.0, metal::min(box_2.z, box_2.w) * 0.5);
                metal::float4 _e303 = v_7.position;
                metal::float2 _e305 = centred(_e303.xy, box_2, viewport);
                metal::float2 iq = metal::abs(_e305) - ((box_2.zw * 0.5) - metal::float2(inner_radius));
                float inside = (metal::length(metal::max(iq, metal::float2 {})) + metal::min(metal::max(iq.x, iq.y), 0.0)) - inner_radius;
                float aa = metal::length(slope);
                if (box_2.z > 0.0) {
                    local_8 = box_2.w > 0.0;
                } else {
                    local_8 = false;
                }
                bool _e338 = local_8;
                float hollow = _e338 ? metal::saturate(0.5 - (inside / aa)) : 0.0;
                float _e341 = color_1.w;
                color_1.w = _e341 * metal::max(metal::saturate(0.5 - (distance / aa)) - hollow, 0.0);
            } else {
                float _e352 = v_7.shape.z;
                if (_e352 > 0.0) {
                    float _e357 = v_7.shape.w;
                    if (_e357 < 1.5) {
                        float _e361 = color_1.w;
                        Out _e362 = v_7;
                        float _e363 = shadow_outside(_e362, viewport);
                        color_1.w = _e361 * _e363;
                    }
                    float _e366 = color_1.w;
                    float _e369 = v_7.shape.z;
                    float _e370 = edge_blur(distance, _e369);
                    color_1.w = _e366 * _e370;
                } else {
                    float dx = slope.x;
                    float dy = slope.y;
                    float _e383 = viewport.z;
                    float aa_1 = metal::max((radius_1 <= 0.0) ? metal::max(dx, dy) : metal::length(slope), metal::min(0.5, 1.0 / _e383));
                    float outer = metal::saturate(0.5 - (distance / aa_1));
                    float _e394 = v_7.shape.y;
                    float inner = metal::saturate(0.5 - ((distance + _e394) / aa_1));
                    float _e401 = v_7.border.w;
                    float ba = _e401 * (outer - inner);
                    float _e405 = color_1.w;
                    float fa = _e405 * (outer - ba);
                    float alpha = ba + fa;
                    metal::float4 _e411 = v_7.border;
                    metal::float4 _e414 = color_1;
                    metal::float3 rgb_2 = (alpha > 0.0) ? (((_e411.xyz * ba) + (_e414.xyz * fa)) / metal::float3(metal::max(alpha, 0.00001))) : metal::float3 {};
                    color_1 = metal::float4(rgb_2, alpha);
                }
            }
        }
    }
    float _e434 = v_7.options.y;
    if (_e434 > 0.5) {
        tex = given;
        if (!(has_texel)) {
            metal::float2 _e442 = v_7.uv;
            metal::float4 _e444 = atlas.sample(tex_sampler, _e442, metal::bias(-0.5));
            tex = _e444;
        }
        float _e447 = v_7.options.y;
        if (_e447 > 1.5) {
            premultiplied_1 = true;
            metal::float4 _e451 = color_1;
            metal::float4 _e453 = tex;
            float _e457 = color_1.w;
            rgb = (_e451.xyz * _e453.xyz) * _e457;
            float _e461 = color_1.w;
            float _e463 = tex.w;
            color_1.w = _e461 * _e463;
        } else {
            metal::float4 _e465 = color_1;
            metal::float4 _e467 = tex;
            float _e471 = color_1.w;
            float _e473 = tex.w;
            float _e476 = v_7.options.y;
            metal::float4 _e477 = color_1;
            float _e479 = firmness(_e476, _e477.xyz);
            float _e480 = firm(_e473, _e479);
            color_1 = metal::float4(_e465.xyz * _e467.xyz, _e471 * _e480);
        }
    }
    float _e485 = v_7.options.x;
    if (_e485 > 0.0) {
        metal::float2 _e489 = v_7.point;
        metal::float4 _e491 = v_7.fade;
        metal::float4 _e495 = v_7.fade;
        metal::float4 _e498 = v_7.fade;
        metal::float2 _e502 = v_7.point;
        metal::float2 distance_1 = metal::min(_e489 - _e491.xy, (_e495.xy + _e498.zw) - _e502);
        float _e510 = v_7.options.x;
        float f_1 = metal::saturate(metal::min(distance_1.x, distance_1.y) / _e510);
        float _e514 = color_1.w;
        color_1.w = _e514 * f_1;
        float _e516 = scale;
        scale = _e516 * f_1;
    }
    float _e520 = v_7.mask.x;
    if (_e520 > 0.5) {
        float _e525 = v_7.mask.x;
        metal::float4 _e527 = v_7.position;
        float _e529 = region(_e525, _e527.xy, viewport, regions, _buffer_sizes);
        float _e531 = color_1.w;
        color_1.w = _e531 * _e529;
        float _e533 = scale;
        scale = _e533 * _e529;
    }
    float _e537 = v_7.mask.x;
    metal::float4 _e538 = color_1;
    float _e541 = color_1.w;
    float _e544 = color_1.w;
    metal::float3 _e546 = rgb;
    float _e547 = scale;
    float _e550 = color_1.w;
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

metal::float4 basic(
    Basic v_8,
    metal::texture2d<float, metal::access::sample> atlas,
    metal::sampler tex_sampler
) {
    if (v_8.texture > 0.5) {
        metal::float4 tex_1 = atlas.sample(tex_sampler, v_8.uv, metal::bias(-0.5));
        float _e13 = firm(tex_1.w, v_8.firmness);
        float a_2 = v_8.color.w * _e13;
        return metal::float4((v_8.color.xyz * tex_1.xyz) * ((v_8.texture > 1.5) ? v_8.color.w : a_2), a_2);
    }
    return metal::float4(v_8.color.xyz * v_8.color.w, v_8.color.w);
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
        float s = viewport.z;
        metal::float2 _e32 = p;
        metal::float2 _e33 = p;
        metal::float2 _e41 = p;
        metal::float2 _e49 = p;
        metal::float2 _e57 = p;
        metal::float2 out = metal::select(metal::select(_e32, metal::ceil((_e33 * s) - metal::float2(0.001)) / metal::float2(s), _e41 == (v.fade.xy + v.fade.zw)), metal::floor((_e49 * s) + metal::float2(0.001)) / metal::float2(s), _e57 == v.fade.xy);
        metal::float2 _e68 = p;
        along = metal::select(corner_1, (out - v.rect.xy) / v.rect.zw, out != _e68);
        p = out;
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
        metal::mip_filter::nearest,
        metal::coord::normalized
    );
    const Out v_1 = { position_2, varyings_1.uv, {}, varyings_1.color, varyings_1.point, {}, varyings_1.fade, varyings_1.options, varyings_1.shape, varyings_1.border, varyings_1.mask };
    metal::float4 _e1 = shade(v_1, viewport, atlas, regions, tex_sampler, _buffer_sizes);
    return fsOutput { _e1 };
}


struct fs_plainInput {
    metal::float2 uv [[user(loc0), center_perspective]];
    metal::float4 color [[user(loc1), flat]];
    metal::float2 point [[user(loc2), center_perspective]];
    metal::float4 fade [[user(loc3), flat]];
    metal::float4 options [[user(loc4), flat]];
    metal::float4 shape [[user(loc5), flat]];
    metal::float4 border [[user(loc6), flat]];
    metal::float4 mask [[user(loc7), flat]];
};
struct fs_plainOutput {
    metal::float4 member_2 [[color(0)]];
};
fragment fs_plainOutput fs_plain(
  fs_plainInput varyings_2 [[stage_in]]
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
        metal::mip_filter::nearest,
        metal::coord::normalized
    );
    const Out v_2 = { position_3, varyings_2.uv, {}, varyings_2.color, varyings_2.point, {}, varyings_2.fade, varyings_2.options, varyings_2.shape, varyings_2.border, varyings_2.mask };
    metal::float4 _e4 = shade_texel(v_2, metal::float4 {}, false, false, viewport, atlas, regions, tex_sampler, _buffer_sizes);
    return fs_plainOutput { _e4 };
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
  fs_bothInput varyings_3 [[stage_in]]
, metal::float4 position_4 [[position]]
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
        metal::mip_filter::nearest,
        metal::coord::normalized
    );
    const Out v_3 = { position_4, varyings_3.uv, {}, varyings_3.color, varyings_3.point, {}, varyings_3.fade, varyings_3.options, varyings_3.shape, varyings_3.border, varyings_3.mask };
    metal::float4 _e1 = shade(v_3, viewport, atlas, regions, tex_sampler, _buffer_sizes);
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
  vs_basicInput varyings_4 [[stage_in]]
, uint i_1 [[vertex_id]]
, constant metal::float4& viewport [[buffer(0)]]
) {
    const auto rect = varyings_4.rect;
    const auto uv = varyings_4.uv;
    const auto color = varyings_4.color;
    const auto options = varyings_4.options;
    Basic o = {};
    metal::float2 corner_2 = metal::float2(static_cast<float>(i_1 & 1u), static_cast<float>(i_1 >> 1u));
    metal::float2 p_4 = rect.xy + (corner_2 * rect.zw);
    float _e21 = viewport.x;
    float _e31 = viewport.y;
    o.position = metal::float4(((p_4.x / _e21) * 2.0) - 1.0, 1.0 - ((p_4.y / _e31) * 2.0), 0.0, 1.0);
    o.uv = uv.xy + (corner_2 * uv.zw);
    o.color = color;
    o.texture = options.y;
    float _e50 = firmness(options.y, color.xyz);
    o.firmness = _e50;
    Basic _e51 = o;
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
    metal::float4 member_5 [[color(0)]];
};
fragment fs_basicOutput fs_basic(
  fs_basicInput varyings_5 [[stage_in]]
, metal::float4 position_5 [[position]]
, metal::texture2d<float, metal::access::sample> atlas [[texture(0)]]
) {
    constexpr metal::sampler tex_sampler(
        metal::s_address::clamp_to_edge,
        metal::t_address::clamp_to_edge,
        metal::r_address::clamp_to_edge,
        metal::mag_filter::linear,
        metal::min_filter::linear,
        metal::mip_filter::nearest,
        metal::coord::normalized
    );
    const Basic v_4 = { position_5, varyings_5.uv, {}, varyings_5.color, varyings_5.texture, varyings_5.firmness };
    metal::float4 _e1 = basic(v_4, atlas, tex_sampler);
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
  fs_basic_bothInput varyings_6 [[stage_in]]
, metal::float4 position_6 [[position]]
, metal::texture2d<float, metal::access::sample> atlas [[texture(0)]]
) {
    constexpr metal::sampler tex_sampler(
        metal::s_address::clamp_to_edge,
        metal::t_address::clamp_to_edge,
        metal::r_address::clamp_to_edge,
        metal::mag_filter::linear,
        metal::min_filter::linear,
        metal::mip_filter::nearest,
        metal::coord::normalized
    );
    const Basic v_5 = { position_6, varyings_6.uv, {}, varyings_6.color, varyings_6.texture, varyings_6.firmness };
    metal::float4 _e1 = basic(v_5, atlas, tex_sampler);
    const auto _tmp = Both {_e1, _e1};
    return fs_basic_bothOutput { _tmp.retained, _tmp.drawable };
}
