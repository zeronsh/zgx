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
    metal::float2 d = (metal::abs(q) - half_) + metal::float2(radius);
    float sdf = (metal::length(metal::max(d, metal::float2 {})) + metal::min(metal::max(d.x, d.y), 0.0)) - radius;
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

float chrome_lod(
    metal::float2 uv_1,
    metal::texture2d<float, metal::access::sample> atlas
) {
    metal::float2 size = static_cast<metal::float2>(metal::uint2(atlas.get_width(), atlas.get_height()));
    metal::float2 _e5 = metal::dfdx(uv_1 * size);
    metal::float2 _e8 = metal::dfdy(uv_1 * size);
    float raw = metal::log2(metal::max(metal::max(metal::length(_e5), metal::length(_e8)), 0.000001));
    float level = metal::floor(raw);
    return level + metal::max((raw - level) - 0.5, 0.0);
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
            float _e131 = color_1.w;
            Out _e132 = v_7;
            float _e133 = shadow_outside(_e132, viewport);
            float _e141 = v_7.shape.y;
            float _e148 = v_7.shape.z;
            float _e156 = v_7.shape.z;
            float _e164 = v_7.shape.y;
            metal::float4 _e168 = v_7.options;
            metal::float4 _e176 = atlas.sample(tex_sampler, (((metal::float2(static_cast<float>(right), static_cast<float>(bottom)) * (_e141 + 1.0)) + (metal::saturate((metal::float2(radius_1 + (4.0 * _e148)) - q_1) / metal::float2(radius_1 + (8.0 * _e156))) * _e164)) - _e168.xy) / static_cast<metal::float2>(metal::uint2(atlas.get_width(), atlas.get_height())), metal::level(0.0));
            color_1.w = _e131 * (_e133 * metal::dot(_e176.wy, metal::float2(0.99610895, 0.0038910506)));
        } else {
            metal::float2 outside = metal::max(q_1, metal::float2 {});
            float reach = metal::length(outside);
            float distance = (reach + metal::min(metal::max(q_1.x, q_1.y), 0.0)) - radius_1;
            metal::float2 gradient = (reach > 0.0) ? (outside / metal::float2(metal::max(reach, 0.00000000000000000001))) : ((q_1.x > q_1.y) ? metal::float2(1.0, 0.0) : metal::float2(0.0, 1.0));
            float _e213 = viewport.z;
            metal::float2 slope = gradient / metal::float2(_e213);
            float _e218 = v_7.shape.y;
            if (_e218 < 0.0) {
                float _e223 = v_7.shape.x;
                uint a_1 = naga_f2u32(_e223);
                float _e227 = v_7.shape.z;
                uint b_2 = naga_f2u32(_e227);
                metal::float4 sides = metal::float4(static_cast<float>(a_1 & 4095u), static_cast<float>(a_1 >> 12u), static_cast<float>(b_2 & 4095u), static_cast<float>(b_2 >> 12u)) / metal::float4(16.0);
                float across = right ? sides.y : sides.w;
                float down = bottom ? sides.z : sides.x;
                metal::float4 _e252 = v_7.fade;
                metal::float4 _e257 = v_7.fade;
                metal::float4 box_2 = metal::float4(_e252.xy + sides.wx, metal::max((_e257.zw - sides.wx) - sides.yz, metal::float2 {}));
                float inner_radius = metal::clamp(radius_1 - ((across + down) * 0.5), 0.0, metal::min(box_2.z, box_2.w) * 0.5);
                metal::float4 _e278 = v_7.position;
                metal::float2 _e280 = centred(_e278.xy, box_2, viewport);
                metal::float2 iq = metal::abs(_e280) - ((box_2.zw * 0.5) - metal::float2(inner_radius));
                float inside = (metal::length(metal::max(iq, metal::float2 {})) + metal::min(metal::max(iq.x, iq.y), 0.0)) - inner_radius;
                float aa = slope.x + slope.y;
                if (box_2.z > 0.0) {
                    local_8 = box_2.w > 0.0;
                } else {
                    local_8 = false;
                }
                bool _e315 = local_8;
                float hollow = _e315 ? metal::saturate(0.5 - (inside / aa)) : 0.0;
                float _e318 = color_1.w;
                color_1.w = _e318 * metal::max(metal::saturate(0.5 - (distance / aa)) - hollow, 0.0);
            } else {
                float _e329 = v_7.shape.z;
                if (_e329 > 0.0) {
                    float _e334 = v_7.shape.w;
                    if (_e334 < 1.5) {
                        float _e338 = color_1.w;
                        Out _e339 = v_7;
                        float _e340 = shadow_outside(_e339, viewport);
                        color_1.w = _e338 * _e340;
                    }
                    float _e344 = v_7.shape.z;
                    float x = distance / (_e344 * 1.4142135);
                    float x2_ = x * x;
                    float e = metal::sign(x) * metal::sqrt(1.0 - metal::exp((-(x2_) * (1.2732395 + (0.147 * x2_))) / (1.0 + (0.147 * x2_))));
                    float _e367 = color_1.w;
                    color_1.w = _e367 * (0.5 - (0.5 * e));
                } else {
                    float dx = slope.x;
                    float dy = slope.y;
                    float _e384 = viewport.z;
                    float aa_1 = metal::max((radius_1 <= 0.0) ? metal::max(dx, dy) : (dx + dy), metal::min(0.5, 1.0 / _e384));
                    float outer = metal::saturate(0.5 - (distance / aa_1));
                    float _e395 = v_7.shape.y;
                    float inner = metal::saturate(0.5 - ((distance + _e395) / aa_1));
                    float _e402 = v_7.border.w;
                    float ba = _e402 * (outer - inner);
                    float _e406 = color_1.w;
                    float fa = _e406 * (outer - ba);
                    float alpha = ba + fa;
                    metal::float4 _e412 = v_7.border;
                    metal::float4 _e415 = color_1;
                    metal::float3 rgb_2 = (alpha > 0.0) ? (((_e412.xyz * ba) + (_e415.xyz * fa)) / metal::float3(metal::max(alpha, 0.00001))) : metal::float3 {};
                    color_1 = metal::float4(rgb_2, alpha);
                }
            }
        }
    }
    float _e435 = v_7.options.y;
    if (_e435 > 0.5) {
        tex = given;
        if (!(has_texel)) {
            metal::float2 _e443 = v_7.uv;
            metal::float2 _e445 = v_7.uv;
            float _e446 = chrome_lod(_e445, atlas);
            metal::float4 _e447 = atlas.sample(tex_sampler, _e443, metal::level(_e446));
            tex = _e447;
        }
        float _e450 = v_7.options.y;
        if (_e450 > 1.5) {
            premultiplied_1 = true;
            metal::float4 _e454 = color_1;
            metal::float4 _e456 = tex;
            float _e460 = color_1.w;
            rgb = (_e454.xyz * _e456.xyz) * _e460;
            float _e464 = color_1.w;
            float _e466 = tex.w;
            color_1.w = _e464 * _e466;
        } else {
            metal::float4 _e468 = color_1;
            metal::float4 _e470 = tex;
            float _e474 = color_1.w;
            float _e476 = tex.w;
            float _e479 = v_7.options.y;
            metal::float4 _e480 = color_1;
            float _e482 = firmness(_e479, _e480.xyz);
            float _e483 = firm(_e476, _e482);
            color_1 = metal::float4(_e468.xyz * _e470.xyz, _e474 * _e483);
        }
    }
    float _e488 = v_7.options.x;
    if (_e488 > 0.0) {
        metal::float2 _e492 = v_7.point;
        metal::float4 _e494 = v_7.fade;
        metal::float4 _e498 = v_7.fade;
        metal::float4 _e501 = v_7.fade;
        metal::float2 _e505 = v_7.point;
        metal::float2 distance_1 = metal::min(_e492 - _e494.xy, (_e498.xy + _e501.zw) - _e505);
        float _e513 = v_7.options.x;
        float f_1 = metal::saturate(metal::min(distance_1.x, distance_1.y) / _e513);
        float _e517 = color_1.w;
        color_1.w = _e517 * f_1;
        float _e519 = scale;
        scale = _e519 * f_1;
    }
    float _e523 = v_7.mask.x;
    if (_e523 > 0.5) {
        float _e528 = v_7.mask.x;
        metal::float4 _e530 = v_7.position;
        float _e532 = region(_e528, _e530.xy, viewport, regions, _buffer_sizes);
        float _e534 = color_1.w;
        color_1.w = _e534 * _e532;
        float _e536 = scale;
        scale = _e536 * _e532;
    }
    float _e540 = v_7.mask.x;
    metal::float4 _e541 = color_1;
    float _e544 = color_1.w;
    float _e547 = color_1.w;
    metal::float3 _e549 = rgb;
    float _e550 = scale;
    float _e553 = color_1.w;
    bool _e555 = premultiplied_1;
    metal::float4 _e557 = tinted(_e540, _e555 ? metal::float4(_e549 * _e550, _e553) : metal::float4(_e541.xyz * _e544, _e547), regions, _buffer_sizes);
    return _e557;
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
        float _e8 = chrome_lod(v_8.uv, atlas);
        metal::float4 tex_1 = atlas.sample(tex_sampler, v_8.uv, metal::level(_e8));
        float _e14 = firm(tex_1.w, v_8.firmness);
        float a_2 = v_8.color.w * _e14;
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
        w = metal::max((metal::dot(v.border.zw, _e100) + 1.0) - v.options.w, 0.0001);
    }
    float _e110 = position.x;
    float _e113 = viewport.x;
    float _e117 = w;
    float _e119 = w;
    float _e121 = position.y;
    float _e124 = viewport.y;
    float _e130 = w;
    metal::float2 _e134 = along;
    metal::float2 _e140 = p;
    const auto _tmp = Out {metal::float4(((_e110 / _e113) * 2.0) - _e117, _e119 - ((_e121 / _e124) * 2.0), 0.0, _e130), v.uv.xy + (_e134 * v.uv.zw), {}, v.color, _e140, {}, v.fade, v.options, v.shape, v.border, v.mask};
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
        metal::mip_filter::linear,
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
        metal::mip_filter::linear,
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
        metal::mip_filter::linear,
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
        metal::mip_filter::linear,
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
        metal::mip_filter::linear,
        metal::coord::normalized
    );
    const Basic v_5 = { position_6, varyings_6.uv, {}, varyings_6.color, varyings_6.texture, varyings_6.firmness };
    metal::float4 _e1 = basic(v_5, atlas, tex_sampler);
    const auto _tmp = Both {_e1, _e1};
    return fs_basic_bothOutput { _tmp.retained, _tmp.drawable };
}
