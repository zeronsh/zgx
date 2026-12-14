struct NagaConstants {
    int first_vertex;
    int first_instance;
    uint other;
};
cbuffer NagaConstantsBuffer : register(b0) { NagaConstants _NagaConstants; }

struct Blur {
    float4 bounds;
    float4 effect;
    float4 area;
    float4 shape;
    uint4 slots;
    float4 round0_;
    float4 radii0_;
    float4 round1_;
    float4 radii1_;
};

struct Slot {
    float4 atlas;
    float4 region;
    uint4 owner;
    float4 grid;
};

struct Vertex {
    float4 p : SV_Position;
    nointerpolation uint index : LOC0;
};

struct Blend {
    float4 color;
    float weight;
    int _end_pad_0;
    int _end_pad_1;
    int _end_pad_2;
};

struct Both {
    float4 retained : SV_Target0;
    float4 drawable : SV_Target1;
};

struct Mixed {
    float4 color : SV_Target0;
    float4 amount : SV_Target1;
};

Texture2D<float4> source : register(t0);
Texture2D<float4> original : register(t1);
ByteAddressBuffer blurs : register(t2);
ByteAddressBuffer slots : register(t3);
SamplerState linear_ : register(s0);

struct VertexOutput_vs {
    nointerpolation uint index_1 : LOC0;
    float4 p_8 : SV_Position;
};

struct FragmentInput_fs_reduce {
    nointerpolation uint index_2 : LOC0;
    float4 p_9 : SV_Position;
};

struct FragmentInput_fs_reduce4_ {
    nointerpolation uint index_3 : LOC0;
    float4 p_10 : SV_Position;
};

struct FragmentInput_fs_across {
    nointerpolation uint index_4 : LOC0;
    float4 p_11 : SV_Position;
};

struct FragmentInput_fs_down {
    nointerpolation uint index_5 : LOC0;
    float4 p_12 : SV_Position;
};

struct FragmentInput_fs {
    nointerpolation uint index_6 : LOC0;
    float4 p_13 : SV_Position;
};

struct FragmentInput_fs_both {
    nointerpolation uint index_7 : LOC0;
    float4 p_14 : SV_Position;
};

struct FragmentInput_fs_mix {
    nointerpolation uint index_8 : LOC0;
    float4 p_15 : SV_Position;
};

float sigma(Blur b, float2 p)
{
    if ((b.effect.y <= 0.0)) {
        return b.effect.z;
    }
    float2 d_1 = min((p - b.bounds.xy), ((b.bounds.xy + b.bounds.zw) - p));
    float t_2 = clamp((min(d_1.x, d_1.y) / b.effect.y), 0.0, 1.0);
    return ((b.effect.z * t_2) * t_2);
}

int2 mirrored(int2 x, int2 lo, int2 hi)
{
    int2 m = ((x < lo) ? asint(asuint(asint(asuint(asint(asuint(int(2)) * asuint(lo))) - asuint((int(1)).xx))) - asuint(x)) : x);
    return clamp(((m >= hi) ? asint(asuint(asint(asuint(asint(asuint(int(2)) * asuint(hi))) - asuint((int(1)).xx))) - asuint(m)) : m), lo, asint(asuint(hi) - asuint((int(1)).xx)));
}

float4 lerp_(float4 a, float4 b_1, float t)
{
    return ((a * (1.0 - t)) + (b_1 * t));
}

float4 bilerp(float4 a_1, float4 b_2, float4 c, float4 d, float2 t_1)
{
    const float4 _e6 = lerp_(a_1, b_2, t_1.x);
    const float4 _e8 = lerp_(c, d, t_1.x);
    const float4 _e10 = lerp_(_e6, _e8, t_1.y);
    return _e10;
}

float4 texel(int2 c_1, int2 lo_1, int2 hi_1)
{
    const int2 _e4 = mirrored(c_1, lo_1, hi_1);
    float4 _e6 = source.Load(int3(_e4, int(0)));
    return _e6;
}

float4 halves(int2 at)
{
    float4 _e3 = original.Load(int3(at, int(0)));
    return _e3;
}

int2 naga_f2i32(float2 value) {
    return int2(clamp(value, -2147483600.0, 2147483500.0));
}

uint2 NagaDimensions2D(Texture2D<float4> tex)
{
    uint4 ret;
    tex.GetDimensions(0, ret.x, ret.y, ret.z);
    return ret.xy;
}

float4 sampled(Blur b_3, float2 p_1)
{
    bool local = (bool)0;

    int2 lo_2 = naga_f2i32(b_3.area.xy);
    int2 hi_2 = naga_f2i32(b_3.area.zw);
    float2 q = (p_1 - (0.5).xx);
    int2 c_2 = naga_f2i32(floor(q));
    if (all((c_2 >= lo_2))) {
        local = all((asint(asuint(c_2) + asuint((int(1)).xx)) < hi_2));
    } else {
        local = false;
    }
    bool _e23 = local;
    if (_e23) {
        float4 _e31 = source.SampleLevel(linear_, (p_1 / float2(NagaDimensions2D(source))), 0.0);
        return _e31;
    }
    float2 t_3 = (q - floor(q));
    const float4 _e34 = texel(c_2, lo_2, hi_2);
    const float4 _e39 = texel(asint(asuint(c_2) + asuint(int2(int(1), int(0)))), lo_2, hi_2);
    const float4 _e44 = texel(asint(asuint(c_2) + asuint(int2(int(0), int(1)))), lo_2, hi_2);
    const float4 _e48 = texel(asint(asuint(c_2) + asuint((int(1)).xx)), lo_2, hi_2);
    const float4 _e49 = bilerp(_e34, _e39, _e44, _e48, t_3);
    return _e49;
}

float4 half_(Blur b_4, Slot s, float2 k)
{
    const float4 _e11 = sampled(b_4, ((s.grid.xy + (2.0 * k)) + (1.0).xx));
    return _e11;
}

float2 quarter0_(Slot s_1)
{
    return floor(((s_1.region.xy - s_1.grid.xy) / (4.0).xx));
}

int mirror(int x_1, int n)
{
    int m_1 = ((x_1 < int(0)) ? asint(asuint(int(-1)) - asuint(x_1)) : x_1);
    return clamp(((m_1 >= n) ? asint(asuint(asint(asuint(asint(asuint(int(2)) * asuint(n))) - asuint(int(1)))) - asuint(m_1)) : m_1), int(0), asint(asuint(n) - asuint(int(1))));
}

int naga_f2i32(float value) {
    return int(clamp(value, -2147483600.0, 2147483500.0));
}

Slot ConstructSlot(float4 arg0, float4 arg1, uint4 arg2, float4 arg3) {
    Slot ret = (Slot)0;
    ret.atlas = arg0;
    ret.region = arg1;
    ret.owner = arg2;
    ret.grid = arg3;
    return ret;
}

float4 along(Vertex v_7, int2 step_)
{
    float ratio = (float)0;
    float w = 1.0;
    float4 sum = (float4)0;
    float total = 1.0;
    int i_1 = int(1);
    bool local_1 = (bool)0;
    int k_1 = (int)0;

    Slot s_2 = ConstructSlot(asfloat(slots.Load4(v_7.index*64+0)), asfloat(slots.Load4(v_7.index*64+16)), asuint(slots.Load4(v_7.index*64+32)), asfloat(slots.Load4(v_7.index*64+48)));
    int2 o = naga_f2i32(s_2.atlas.xy);
    int2 n_1 = naga_f2i32(s_2.atlas.zw);
    int2 l = asint(asuint(naga_f2i32(v_7.p.xy)) - asuint(o));
    float st = (s_2.grid.w / dot(s_2.region.zw, float2(step_)));
    int r = naga_f2i32(ceil((3.0 * st)));
    float q_1 = exp((-0.5 / (st * st)));
    int at_1 = dot(l, step_);
    int extent = dot(n_1, step_);
    float2 size = float2(NagaDimensions2D(source));
    float2 axis = float2(step_);
    ratio = q_1;
    float4 _e43 = source.Load(int3(asint(asuint(o) + asuint(l)), int(0)));
    sum = _e43;
    uint2 loop_bound = uint2(4294967295u, 4294967295u);
    bool loop_init = true;
    while(true) {
        if (all(loop_bound == uint2(0u, 0u))) { break; }
        loop_bound -= uint2(loop_bound.y == 0u, 1u);
        if (!loop_init) {
            int _e154 = i_1;
            i_1 = asint(asuint(_e154) + asuint(int(2)));
        }
        loop_init = false;
        int _e49 = i_1;
        if ((_e49 <= r)) {
        } else {
            break;
        }
        {
            float _e51 = w;
            float _e52 = ratio;
            w = (_e51 * _e52);
            float _e54 = ratio;
            ratio = (_e54 * (q_1 * q_1));
            float wa = w;
            float _e58 = w;
            float _e59 = ratio;
            w = (_e58 * _e59);
            float _e61 = ratio;
            ratio = (_e61 * (q_1 * q_1));
            float _e65 = w;
            int _e66 = i_1;
            float wb = ((_e66 < r) ? _e65 : 0.0);
            int _e69 = i_1;
            if ((asint(asuint(asint(asuint(at_1) - asuint(_e69))) - asuint(int(1))) >= int(0))) {
                int _e77 = i_1;
                local_1 = (asint(asuint(asint(asuint(at_1) + asuint(_e77))) + asuint(int(1))) < extent);
            } else {
                local_1 = false;
            }
            bool _e83 = local_1;
            if (_e83) {
                int _e84 = i_1;
                float2 offset = (axis * (float(_e84) + (wb / (wa + wb))));
                float2 center_ = (float2(asint(asuint(o) + asuint(l))) + (0.5).xx);
                float4 _e95 = sum;
                float4 _e101 = source.SampleLevel(linear_, ((center_ - offset) / size), 0.0);
                float4 _e107 = source.SampleLevel(linear_, ((center_ + offset) / size), 0.0);
                sum = (_e95 + ((_e101 + _e107) * (wa + wb)));
            } else {
                k_1 = int(0);
                uint2 loop_bound_1 = uint2(4294967295u, 4294967295u);
                bool loop_init_1 = true;
                while(true) {
                    if (all(loop_bound_1 == uint2(0u, 0u))) { break; }
                    loop_bound_1 -= uint2(loop_bound_1.y == 0u, 1u);
                    if (!loop_init_1) {
                        int _e147 = k_1;
                        k_1 = asint(asuint(_e147) + asuint(int(1)));
                    }
                    loop_init_1 = false;
                    int _e114 = k_1;
                    if ((_e114 < int(2))) {
                    } else {
                        break;
                    }
                    {
                        int _e117 = i_1;
                        int _e118 = k_1;
                        int j = asint(asuint(_e117) + asuint(_e118));
                        const int _e121 = mirror(asint(asuint(at_1) - asuint(j)), extent);
                        const int _e123 = mirror(asint(asuint(at_1) + asuint(j)), extent);
                        int2 across = asint(asuint(l) - asuint(asint(asuint(step_) * asuint(at_1))));
                        float4 _e126 = sum;
                        float4 _e132 = source.Load(int3(asint(asuint(asint(asuint(o) + asuint(across))) + asuint(asint(asuint(step_) * asuint(_e121)))), int(0)));
                        float4 _e138 = source.Load(int3(asint(asuint(asint(asuint(o) + asuint(across))) + asuint(asint(asuint(step_) * asuint(_e123)))), int(0)));
                        int _e140 = k_1;
                        sum = (_e126 + ((_e132 + _e138) * ((_e140 == int(1)) ? wb : wa)));
                    }
                }
            }
            float _e149 = total;
            total = (_e149 + (2.0 * (wa + wb)));
        }
    }
    float4 _e157 = sum;
    float _e158 = total;
    return (_e157 / (_e158).xxxx);
}

float coverage(Blur b_5, float2 p_2)
{
    float2 half_1 = (b_5.bounds.zw * 0.5);
    float2 q_2 = ((p_2 - b_5.bounds.xy) - half_1);
    float r_1 = ((q_2.y < 0.0) ? ((q_2.x > 0.0) ? b_5.shape.y : b_5.shape.x) : ((q_2.x > 0.0) ? b_5.shape.z : b_5.shape.w));
    if ((r_1 <= 0.0)) {
        return 1.0;
    }
    float2 d_2 = ((abs(q_2) - half_1) + (r_1).xx);
    float sdf = ((length(max(d_2, (0.0).xx)) + min(max(d_2.x, d_2.y), 0.0)) - r_1);
    return clamp((0.5 - sdf), 0.0, 1.0);
}

float kept(float4 box, float4 radii, float2 p_3)
{
    if ((box.z < 0.0)) {
        return 1.0;
    }
    float2 half_size = (box.zw * 0.5);
    float2 q_3 = ((p_3 - box.xy) - half_size);
    float radius = ((q_3.y < 0.0) ? ((q_3.x > 0.0) ? radii.y : radii.x) : ((q_3.x > 0.0) ? radii.z : radii.w));
    float2 d_3 = ((abs(q_3) - half_size) + (radius).xx);
    return clamp((0.5 - ((length(max(d_3, (0.0).xx)) + min(max(d_3.x, d_3.y), 0.0)) - radius)), 0.0, 1.0);
}

float amount(Blur b_6, float2 p_4)
{
    const float _e4 = coverage(b_6, p_4);
    const float _e8 = kept(b_6.round0_, b_6.radii0_, p_4);
    const float _e12 = kept(b_6.round1_, b_6.radii1_, p_4);
    return (((b_6.effect.x * _e4) * _e8) * _e12);
}

float4 level(Blur b_7, uint k_2, float2 p_5)
{
    Slot s_3 = ConstructSlot(asfloat(slots.Load4((b_7.slots.x + k_2)*64+0)), asfloat(slots.Load4((b_7.slots.x + k_2)*64+16)), asuint(slots.Load4((b_7.slots.x + k_2)*64+32)), asfloat(slots.Load4((b_7.slots.x + k_2)*64+48)));
    float2 t_4 = clamp((((p_5 - s_3.region.xy) / s_3.region.zw) - (0.5).xx), (0.0).xx, (s_3.atlas.zw - (1.0).xx));
    float4 _e39 = source.SampleLevel(linear_, (((s_3.atlas.xy + t_4) + (0.5).xx) / float2(NagaDimensions2D(source))), 0.0);
    return _e39;
}

Blend ConstructBlend(float4 arg0, float arg1) {
    Blend ret = (Blend)0;
    ret.color = arg0;
    ret.weight = arg1;
    return ret;
}

uint naga_f2u32(float value) {
    return uint(clamp(value, 0.0, 4294967000.0));
}

Blend blurred(Blur b_8, float2 p_6)
{
    uint n_2 = b_8.slots.y;
    if ((n_2 == 1u)) {
        const float4 _e7 = level(b_8, 0u, p_6);
        const Blend blend = ConstructBlend(_e7, 1.0);
        return blend;
    }
    const float _e10 = sigma(b_8, p_6);
    if ((_e10 <= b_8.effect.w)) {
        const float4 _e16 = level(b_8, (n_2 - 1u), p_6);
        const Blend blend_1 = ConstructBlend(_e16, (_e10 / b_8.effect.w));
        return blend_1;
    }
    float octave = log2((b_8.effect.z / _e10));
    uint k_3 = naga_f2u32(min(floor(octave), float((n_2 - 2u))));
    const float4 _e31 = level(b_8, k_3, p_6);
    const float4 _e34 = level(b_8, (k_3 + 1u), p_6);
    const float4 _e40 = lerp_(_e31, _e34, clamp((octave - float(k_3)), 0.0, 1.0));
    const Blend blend_2 = ConstructBlend(_e40, 1.0);
    return blend_2;
}

float4 composite(Blur b_9, float4 p_7)
{
    Slot s_4 = ConstructSlot(asfloat(slots.Load4(b_9.slots.z*64+0)), asfloat(slots.Load4(b_9.slots.z*64+16)), asuint(slots.Load4(b_9.slots.z*64+32)), asfloat(slots.Load4(b_9.slots.z*64+48)));
    float4 before = original.Load(int3(asint(asuint(naga_f2i32(s_4.atlas.xy)) + asuint(naga_f2i32((p_7.xy - s_4.region.xy)))), int(0)));
    const Blend _e20 = blurred(b_9, p_7.xy);
    const float _e23 = amount(b_9, p_7.xy);
    const float4 _e26 = lerp_(before, _e20.color, (_e23 * _e20.weight));
    return _e26;
}

Vertex ConstructVertex(float4 arg0, uint arg1) {
    Vertex ret = (Vertex)0;
    ret.p = arg0;
    ret.index = arg1;
    return ret;
}

VertexOutput_vs vs(uint i : SV_VertexID, uint index : SV_InstanceID)
{
    float2 p_16 = ((float2(float((((_NagaConstants.first_vertex + i) << 1u) & 2u)), float(((_NagaConstants.first_vertex + i) & 2u))) * 2.0) - (1.0).xx);
    const Vertex vertex = ConstructVertex(float4(p_16, 0.0, 1.0), (_NagaConstants.first_instance + index));
    const VertexOutput_vs vertex_1 = { vertex.index, vertex.p };
    return vertex_1;
}

Blur ConstructBlur(float4 arg0, float4 arg1, float4 arg2, float4 arg3, uint4 arg4, float4 arg5, float4 arg6, float4 arg7, float4 arg8) {
    Blur ret = (Blur)0;
    ret.bounds = arg0;
    ret.effect = arg1;
    ret.area = arg2;
    ret.shape = arg3;
    ret.slots = arg4;
    ret.round0_ = arg5;
    ret.radii0_ = arg6;
    ret.round1_ = arg7;
    ret.radii1_ = arg8;
    return ret;
}

float4 fs_reduce(FragmentInput_fs_reduce fragmentinput_fs_reduce) : SV_Target0
{
    Vertex v = { fragmentinput_fs_reduce.p_9, fragmentinput_fs_reduce.index_2 };
    Slot s_5 = ConstructSlot(asfloat(slots.Load4(v.index*64+0)), asfloat(slots.Load4(v.index*64+16)), asuint(slots.Load4(v.index*64+32)), asfloat(slots.Load4(v.index*64+48)));
    Blur b_10 = ConstructBlur(asfloat(blurs.Load4(s_5.owner.x*144+0)), asfloat(blurs.Load4(s_5.owner.x*144+16)), asfloat(blurs.Load4(s_5.owner.x*144+32)), asfloat(blurs.Load4(s_5.owner.x*144+48)), asuint(blurs.Load4(s_5.owner.x*144+64)), asfloat(blurs.Load4(s_5.owner.x*144+80)), asfloat(blurs.Load4(s_5.owner.x*144+96)), asfloat(blurs.Load4(s_5.owner.x*144+112)), asfloat(blurs.Load4(s_5.owner.x*144+128)));
    float2 p_17 = (s_5.region.xy + ((v.p.xy - s_5.atlas.xy) * s_5.region.zw));
    switch(naga_f2i32(s_5.grid.z)) {
        case 1: {
            const float4 _e32 = texel(naga_f2i32(floor(p_17)), naga_f2i32(b_10.area.xy), naga_f2i32(b_10.area.zw));
            return _e32;
        }
        case 2: {
            const float4 _e33 = sampled(b_10, p_17);
            return _e33;
        }
        case 4: {
            float2 u = (((p_17 - s_5.grid.xy) / (2.0).xx) - (0.5).xx);
            float2 k_4 = floor(u);
            float2 t_5 = (u - k_4);
            const float4 _e45 = half_(b_10, s_5, k_4);
            const float4 _e50 = half_(b_10, s_5, (k_4 + float2(1.0, 0.0)));
            const float4 _e55 = half_(b_10, s_5, (k_4 + float2(0.0, 1.0)));
            const float4 _e59 = half_(b_10, s_5, (k_4 + (1.0).xx));
            const float4 _e60 = bilerp(_e45, _e50, _e55, _e59, t_5);
            return _e60;
        }
        default: {
            float2 u_1 = (((p_17 - s_5.grid.xy) / (4.0).xx) - (0.5).xx);
            float2 k_5 = floor(u_1);
            float2 t_6 = (u_1 - k_5);
            int2 o_1 = asint(asuint(int(2)) * asuint(naga_f2i32(s_5.atlas.xy)));
            int2 n_3 = asint(asuint(int(2)) * asuint(naga_f2i32(s_5.atlas.zw)));
            const float2 _e82 = quarter0_(s_5);
            int2 j_1 = naga_f2i32((k_5 - _e82));
            int2 at_2 = asint(asuint(o_1) + asuint(clamp(j_1, (int(0)).xx, asint(asuint(n_3) - asuint((int(1)).xx)))));
            int2 next = asint(asuint(o_1) + asuint(clamp(asint(asuint(j_1) + asuint((int(1)).xx)), (int(0)).xx, asint(asuint(n_3) - asuint((int(1)).xx)))));
            const float4 _e102 = halves(at_2);
            const float4 _e106 = halves(int2(next.x, at_2.y));
            const float4 _e110 = halves(int2(at_2.x, next.y));
            const float4 _e111 = halves(next);
            const float4 _e112 = bilerp(_e102, _e106, _e110, _e111, t_6);
            return _e112;
        }
    }
}

float4 fs_reduce4_(FragmentInput_fs_reduce4_ fragmentinput_fs_reduce4_) : SV_Target0
{
    Vertex v_1 = { fragmentinput_fs_reduce4_.p_10, fragmentinput_fs_reduce4_.index_3 };
    Slot s_6 = ConstructSlot(asfloat(slots.Load4(v_1.index*64+0)), asfloat(slots.Load4(v_1.index*64+16)), asuint(slots.Load4(v_1.index*64+32)), asfloat(slots.Load4(v_1.index*64+48)));
    Blur b_11 = ConstructBlur(asfloat(blurs.Load4(s_6.owner.x*144+0)), asfloat(blurs.Load4(s_6.owner.x*144+16)), asfloat(blurs.Load4(s_6.owner.x*144+32)), asfloat(blurs.Load4(s_6.owner.x*144+48)), asuint(blurs.Load4(s_6.owner.x*144+64)), asfloat(blurs.Load4(s_6.owner.x*144+80)), asfloat(blurs.Load4(s_6.owner.x*144+96)), asfloat(blurs.Load4(s_6.owner.x*144+112)), asfloat(blurs.Load4(s_6.owner.x*144+128)));
    const float2 _e11 = quarter0_(s_6);
    float2 k_6 = (2.0 * ((_e11 + floor(v_1.p.xy)) - (2.0 * s_6.atlas.xy)));
    const float4 _e22 = half_(b_11, s_6, k_6);
    const float4 _e27 = half_(b_11, s_6, (k_6 + float2(1.0, 0.0)));
    const float4 _e33 = half_(b_11, s_6, (k_6 + float2(0.0, 1.0)));
    const float4 _e38 = half_(b_11, s_6, (k_6 + (1.0).xx));
    return ((((_e22 + _e27) + _e33) + _e38) * 0.25);
}

float4 fs_across(FragmentInput_fs_across fragmentinput_fs_across) : SV_Target0
{
    Vertex v_2 = { fragmentinput_fs_across.p_11, fragmentinput_fs_across.index_4 };
    const float4 _e4 = along(v_2, int2(int(1), int(0)));
    return _e4;
}

float4 fs_down(FragmentInput_fs_down fragmentinput_fs_down) : SV_Target0
{
    Vertex v_3 = { fragmentinput_fs_down.p_12, fragmentinput_fs_down.index_5 };
    const float4 _e4 = along(v_3, int2(int(0), int(1)));
    return _e4;
}

float4 fs(FragmentInput_fs fragmentinput_fs) : SV_Target0
{
    Vertex v_4 = { fragmentinput_fs.p_13, fragmentinput_fs.index_6 };
    Blur _e4 = ConstructBlur(asfloat(blurs.Load4(v_4.index*144+0)), asfloat(blurs.Load4(v_4.index*144+16)), asfloat(blurs.Load4(v_4.index*144+32)), asfloat(blurs.Load4(v_4.index*144+48)), asuint(blurs.Load4(v_4.index*144+64)), asfloat(blurs.Load4(v_4.index*144+80)), asfloat(blurs.Load4(v_4.index*144+96)), asfloat(blurs.Load4(v_4.index*144+112)), asfloat(blurs.Load4(v_4.index*144+128)));
    const float4 _e6 = composite(_e4, v_4.p);
    return _e6;
}

Both ConstructBoth(float4 arg0, float4 arg1) {
    Both ret = (Both)0;
    ret.retained = arg0;
    ret.drawable = arg1;
    return ret;
}

Both fs_both(FragmentInput_fs_both fragmentinput_fs_both)
{
    Vertex v_5 = { fragmentinput_fs_both.p_14, fragmentinput_fs_both.index_7 };
    Blur _e4 = ConstructBlur(asfloat(blurs.Load4(v_5.index*144+0)), asfloat(blurs.Load4(v_5.index*144+16)), asfloat(blurs.Load4(v_5.index*144+32)), asfloat(blurs.Load4(v_5.index*144+48)), asuint(blurs.Load4(v_5.index*144+64)), asfloat(blurs.Load4(v_5.index*144+80)), asfloat(blurs.Load4(v_5.index*144+96)), asfloat(blurs.Load4(v_5.index*144+112)), asfloat(blurs.Load4(v_5.index*144+128)));
    const float4 _e6 = composite(_e4, v_5.p);
    const Both both = ConstructBoth(_e6, _e6);
    return both;
}

Mixed ConstructMixed(float4 arg0, float4 arg1) {
    Mixed ret = (Mixed)0;
    ret.color = arg0;
    ret.amount = arg1;
    return ret;
}

Mixed fs_mix(FragmentInput_fs_mix fragmentinput_fs_mix)
{
    Vertex v_6 = { fragmentinput_fs_mix.p_15, fragmentinput_fs_mix.index_8 };
    Blur b_12 = ConstructBlur(asfloat(blurs.Load4(v_6.index*144+0)), asfloat(blurs.Load4(v_6.index*144+16)), asfloat(blurs.Load4(v_6.index*144+32)), asfloat(blurs.Load4(v_6.index*144+48)), asuint(blurs.Load4(v_6.index*144+64)), asfloat(blurs.Load4(v_6.index*144+80)), asfloat(blurs.Load4(v_6.index*144+96)), asfloat(blurs.Load4(v_6.index*144+112)), asfloat(blurs.Load4(v_6.index*144+128)));
    const Blend _e7 = blurred(b_12, v_6.p.xy);
    const float _e10 = amount(b_12, v_6.p.xy);
    float a_2 = (_e10 * _e7.weight);
    const Mixed mixed = ConstructMixed((_e7.color * a_2), (a_2).xxxx);
    return mixed;
}
