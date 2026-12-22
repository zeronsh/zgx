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

struct FragmentInput_fs_plain {
    nointerpolation uint index_7 : LOC0;
    float4 p_14 : SV_Position;
};

struct FragmentInput_fs_both {
    nointerpolation uint index_8 : LOC0;
    float4 p_15 : SV_Position;
};

struct FragmentInput_fs_both_plain {
    nointerpolation uint index_9 : LOC0;
    float4 p_16 : SV_Position;
};

struct FragmentInput_fs_mix {
    nointerpolation uint index_10 : LOC0;
    float4 p_17 : SV_Position;
};

struct FragmentInput_fs_mix_plain {
    nointerpolation uint index_11 : LOC0;
    float4 p_18 : SV_Position;
};

float sigma(Blur b, float2 p)
{
    if ((b.effect.y <= 0.0)) {
        return b.effect.z;
    }
    float2 d = min((p - b.bounds.xy), ((b.bounds.xy + b.bounds.zw) - p));
    float t = clamp((min(d.x, d.y) / b.effect.y), 0.0, 1.0);
    return ((b.effect.z * t) * t);
}

float4 tap(int2 start, int x_2, int y_2, float2 size)
{
    float4 _e14 = source.SampleLevel(linear_, ((float2(asint(asuint(start) + asuint(int2(x_2, y_2)))) + (1.0).xx) / size), 0.0);
    return _e14;
}

int2 mirrored(int2 x_3, int2 lo, int2 hi)
{
    int2 m = ((x_3 < lo) ? asint(asuint(asint(asuint(asint(asuint(int(2)) * asuint(lo))) - asuint((int(1)).xx))) - asuint(x_3)) : x_3);
    return clamp(((m >= hi) ? asint(asuint(asint(asuint(asint(asuint(int(2)) * asuint(hi))) - asuint((int(1)).xx))) - asuint(m)) : m), lo, asint(asuint(hi) - asuint((int(1)).xx)));
}

int mirror(int x_4, int n)
{
    int m_1 = ((x_4 < int(0)) ? asint(asuint(int(-1)) - asuint(x_4)) : x_4);
    return clamp(((m_1 >= n) ? asint(asuint(asint(asuint(asint(asuint(int(2)) * asuint(n))) - asuint(int(1)))) - asuint(m_1)) : m_1), int(0), asint(asuint(n) - asuint(int(1))));
}

int2 naga_f2i32(float2 value) {
    return int2(clamp(value, -2147483600.0, 2147483500.0));
}

int naga_f2i32(float value) {
    return int(clamp(value, -2147483600.0, 2147483500.0));
}

Slot ConstructSlot(float4 arg0, float4 arg1, uint4 arg2) {
    Slot ret = (Slot)0;
    ret.atlas = arg0;
    ret.region = arg1;
    ret.owner = arg2;
    return ret;
}

uint2 NagaDimensions2D(Texture2D<float4> tex)
{
    uint4 ret;
    tex.GetDimensions(0, ret.x, ret.y, ret.z);
    return ret.xy;
}

float4 along(Vertex v_10, int2 step_)
{
    float ratio = (float)0;
    float w = 1.0;
    float4 sum_2 = (float4)0;
    float total = 1.0;
    int i_1 = int(1);
    bool local_2 = (bool)0;
    int k = (int)0;

    Slot s = ConstructSlot(asfloat(slots.Load4(v_10.index*48+0)), asfloat(slots.Load4(v_10.index*48+16)), asuint(slots.Load4(v_10.index*48+32)));
    int2 o = naga_f2i32(s.atlas.xy);
    int2 n_1 = naga_f2i32(s.atlas.zw);
    int2 l = asint(asuint(naga_f2i32(v_10.p.xy)) - asuint(o));
    float st = s.region.w;
    int r = naga_f2i32(ceil((3.0 * st)));
    float q = exp((-0.5 / (st * st)));
    int at = dot(l, step_);
    int extent = dot(n_1, step_);
    float2 size_1 = float2(NagaDimensions2D(source));
    float2 axis = float2(step_);
    ratio = q;
    float4 _e38 = source.Load(int3(asint(asuint(o) + asuint(l)), int(0)));
    sum_2 = _e38;
    uint2 loop_bound = uint2(4294967295u, 4294967295u);
    bool loop_init = true;
    while(true) {
        if (all(loop_bound == uint2(0u, 0u))) { break; }
        loop_bound -= uint2(loop_bound.y == 0u, 1u);
        if (!loop_init) {
            int _e149 = i_1;
            i_1 = asint(asuint(_e149) + asuint(int(2)));
        }
        loop_init = false;
        int _e44 = i_1;
        if ((_e44 <= r)) {
        } else {
            break;
        }
        {
            float _e46 = w;
            float _e47 = ratio;
            w = (_e46 * _e47);
            float _e49 = ratio;
            ratio = (_e49 * (q * q));
            float wa = w;
            float _e53 = w;
            float _e54 = ratio;
            w = (_e53 * _e54);
            float _e56 = ratio;
            ratio = (_e56 * (q * q));
            float _e60 = w;
            int _e61 = i_1;
            float wb = ((_e61 < r) ? _e60 : 0.0);
            int _e64 = i_1;
            if ((asint(asuint(asint(asuint(at) - asuint(_e64))) - asuint(int(1))) >= int(0))) {
                int _e72 = i_1;
                local_2 = (asint(asuint(asint(asuint(at) + asuint(_e72))) + asuint(int(1))) < extent);
            } else {
                local_2 = false;
            }
            bool _e78 = local_2;
            if (_e78) {
                int _e79 = i_1;
                float2 offset = (axis * (float(_e79) + (wb / (wa + wb))));
                float2 center_ = (float2(asint(asuint(o) + asuint(l))) + (0.5).xx);
                float4 _e90 = sum_2;
                float4 _e96 = source.SampleLevel(linear_, ((center_ - offset) / size_1), 0.0);
                float4 _e102 = source.SampleLevel(linear_, ((center_ + offset) / size_1), 0.0);
                sum_2 = (_e90 + ((_e96 + _e102) * (wa + wb)));
            } else {
                k = int(0);
                uint2 loop_bound_1 = uint2(4294967295u, 4294967295u);
                bool loop_init_1 = true;
                while(true) {
                    if (all(loop_bound_1 == uint2(0u, 0u))) { break; }
                    loop_bound_1 -= uint2(loop_bound_1.y == 0u, 1u);
                    if (!loop_init_1) {
                        int _e142 = k;
                        k = asint(asuint(_e142) + asuint(int(1)));
                    }
                    loop_init_1 = false;
                    int _e109 = k;
                    if ((_e109 < int(2))) {
                    } else {
                        break;
                    }
                    {
                        int _e112 = i_1;
                        int _e113 = k;
                        int j = asint(asuint(_e112) + asuint(_e113));
                        const int _e116 = mirror(asint(asuint(at) - asuint(j)), extent);
                        const int _e118 = mirror(asint(asuint(at) + asuint(j)), extent);
                        int2 across = asint(asuint(l) - asuint(asint(asuint(step_) * asuint(at))));
                        float4 _e121 = sum_2;
                        float4 _e127 = source.Load(int3(asint(asuint(asint(asuint(o) + asuint(across))) + asuint(asint(asuint(step_) * asuint(_e116)))), int(0)));
                        float4 _e133 = source.Load(int3(asint(asuint(asint(asuint(o) + asuint(across))) + asuint(asint(asuint(step_) * asuint(_e118)))), int(0)));
                        int _e135 = k;
                        sum_2 = (_e121 + ((_e127 + _e133) * ((_e135 == int(1)) ? wb : wa)));
                    }
                }
            }
            float _e144 = total;
            total = (_e144 + (2.0 * (wa + wb)));
        }
    }
    float4 _e152 = sum_2;
    float _e153 = total;
    return (_e152 / (_e153).xxxx);
}

float coverage(Blur b_1, float2 p_1)
{
    float2 half_ = (b_1.bounds.zw * 0.5);
    float2 q_1 = ((p_1 - b_1.bounds.xy) - half_);
    float r_1 = ((q_1.y < 0.0) ? ((q_1.x > 0.0) ? b_1.shape.y : b_1.shape.x) : ((q_1.x > 0.0) ? b_1.shape.z : b_1.shape.w));
    if ((r_1 <= 0.0)) {
        return 1.0;
    }
    float2 d_1 = ((abs(q_1) - half_) + (r_1).xx);
    float sdf = ((length(max(d_1, (0.0).xx)) + min(max(d_1.x, d_1.y), 0.0)) - r_1);
    return clamp((0.5 - sdf), 0.0, 1.0);
}

float kept(float4 box, float4 radii, float2 p_2)
{
    if ((box.z < 0.0)) {
        return 1.0;
    }
    float2 half_size = (box.zw * 0.5);
    float2 q_2 = ((p_2 - box.xy) - half_size);
    float radius = ((q_2.y < 0.0) ? ((q_2.x > 0.0) ? radii.y : radii.x) : ((q_2.x > 0.0) ? radii.z : radii.w));
    float2 d_2 = ((abs(q_2) - half_size) + (radius).xx);
    return clamp((0.5 - ((length(max(d_2, (0.0).xx)) + min(max(d_2.x, d_2.y), 0.0)) - radius)), 0.0, 1.0);
}

float amount(Blur b_2, float2 p_3)
{
    const float _e4 = coverage(b_2, p_3);
    const float _e8 = kept(b_2.round0_, b_2.radii0_, p_3);
    const float _e12 = kept(b_2.round1_, b_2.radii1_, p_3);
    return (((b_2.effect.x * _e4) * _e8) * _e12);
}

float4 level(Blur b_3, uint k_1, float2 p_4)
{
    Slot s_1 = ConstructSlot(asfloat(slots.Load4((b_3.slots.x + k_1)*48+0)), asfloat(slots.Load4((b_3.slots.x + k_1)*48+16)), asuint(slots.Load4((b_3.slots.x + k_1)*48+32)));
    float2 t_1 = clamp((((p_4 - s_1.region.xy) / (s_1.region.z).xx) - (0.5).xx), (0.0).xx, (s_1.atlas.zw - (1.0).xx));
    float4 _e40 = source.SampleLevel(linear_, (((s_1.atlas.xy + t_1) + (0.5).xx) / float2(NagaDimensions2D(source))), 0.0);
    return _e40;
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

Blend blurred(Blur b_4, float2 p_5)
{
    uint n_2 = b_4.slots.y;
    if ((n_2 == 1u)) {
        const float4 _e7 = level(b_4, 0u, p_5);
        const Blend blend = ConstructBlend(_e7, 1.0);
        return blend;
    }
    const float _e10 = sigma(b_4, p_5);
    if ((_e10 <= b_4.effect.w)) {
        const float4 _e16 = level(b_4, (n_2 - 1u), p_5);
        const Blend blend_1 = ConstructBlend(_e16, (_e10 / b_4.effect.w));
        return blend_1;
    }
    float octave = log2((b_4.effect.z / _e10));
    uint k_3 = naga_f2u32(min(floor(octave), float((n_2 - 2u))));
    const float4 _e31 = level(b_4, k_3, p_5);
    const float4 _e34 = level(b_4, (k_3 + 1u), p_5);
    const Blend blend_2 = ConstructBlend(lerp(_e31, _e34, clamp((octave - float(k_3)), 0.0, 1.0)), 1.0);
    return blend_2;
}

float4 colored(Blur b_5, float4 c)
{
    bool local_3 = (bool)0;
    float3 rgb = (float3)0;
    uint k_2 = (uint)0;

    uint w_1 = b_5.slots.w;
    if (!((w_1 == 0u))) {
        local_3 = (c.w <= 0.0);
    } else {
        local_3 = true;
    }
    bool _e13 = local_3;
    if (_e13) {
        return c;
    }
    rgb = (c.xyz / (c.w).xxx);
    k_2 = (w_1 >> 3u);
    uint2 loop_bound_2 = uint2(4294967295u, 4294967295u);
    bool loop_init_2 = true;
    while(true) {
        if (all(loop_bound_2 == uint2(0u, 0u))) { break; }
        loop_bound_2 -= uint2(loop_bound_2.y == 0u, 1u);
        if (!loop_init_2) {
            uint _e57 = k_2;
            k_2 = (_e57 + 1u);
        }
        loop_init_2 = false;
        uint _e22 = k_2;
        if ((_e22 < ((w_1 >> 3u) + (w_1 & 7u)))) {
        } else {
            break;
        }
        {
            uint _e30 = k_2;
            Slot m_2 = ConstructSlot(asfloat(slots.Load4(_e30*48+0)), asfloat(slots.Load4(_e30*48+16)), asuint(slots.Load4(_e30*48+32)));
            float4 blue = asfloat(m_2.owner);
            float3 _e37 = rgb;
            float3 _e44 = rgb;
            float3 _e50 = rgb;
            rgb = saturate(float3((dot(m_2.atlas.xyz, _e37) + m_2.atlas.w), (dot(m_2.region.xyz, _e44) + m_2.region.w), (dot(blue.xyz, _e50) + blue.w)));
        }
    }
    float3 _e59 = rgb;
    return float4((_e59 * c.w), c.w);
}

float4 composite(Blur b_6, float4 p_6, bool colors)
{
    float4 color = (float4)0;

    Slot s_2 = ConstructSlot(asfloat(slots.Load4(b_6.slots.z*48+0)), asfloat(slots.Load4(b_6.slots.z*48+16)), asuint(slots.Load4(b_6.slots.z*48+32)));
    float4 before = original.Load(int3(asint(asuint(naga_f2i32(s_2.atlas.xy)) + asuint(naga_f2i32((p_6.xy - s_2.region.xy)))), int(0)));
    const Blend _e21 = blurred(b_6, p_6.xy);
    color = _e21.color;
    if (colors) {
        float4 _e24 = color;
        const float4 _e25 = colored(b_6, _e24);
        color = _e25;
    }
    float4 _e26 = color;
    const float _e28 = amount(b_6, p_6.xy);
    return lerp(before, _e26, (_e28 * _e21.weight));
}

Mixed ConstructMixed(float4 arg0, float4 arg1) {
    Mixed ret = (Mixed)0;
    ret.color = arg0;
    ret.amount = arg1;
    return ret;
}

Mixed mixed(Blur b_7, float2 p_7, bool colors_1)
{
    float4 color_1 = (float4)0;

    const Blend _e3 = blurred(b_7, p_7);
    const float _e4 = amount(b_7, p_7);
    float a = (_e4 * _e3.weight);
    color_1 = _e3.color;
    if (colors_1) {
        float4 _e9 = color_1;
        const float4 _e10 = colored(b_7, _e9);
        color_1 = _e10;
    }
    float4 _e11 = color_1;
    const Mixed mixed_1 = ConstructMixed((_e11 * a), (a).xxxx);
    return mixed_1;
}

Vertex ConstructVertex(float4 arg0, uint arg1) {
    Vertex ret = (Vertex)0;
    ret.p = arg0;
    ret.index = arg1;
    return ret;
}

VertexOutput_vs vs(uint i : SV_VertexID, uint index : SV_InstanceID)
{
    float2 p_19 = ((float2(float((((_NagaConstants.first_vertex + i) << 1u) & 2u)), float(((_NagaConstants.first_vertex + i) & 2u))) * 2.0) - (1.0).xx);
    const Vertex vertex = ConstructVertex(float4(p_19, 0.0, 1.0), (_NagaConstants.first_instance + index));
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
    float4 sum = (0.0).xxxx;
    bool local = (bool)0;
    bool local_1 = (bool)0;
    int y = int(0);
    int x = (int)0;
    int y_1 = int(0);
    int x_1 = (int)0;

    Slot s_3 = ConstructSlot(asfloat(slots.Load4(v.index*48+0)), asfloat(slots.Load4(v.index*48+16)), asuint(slots.Load4(v.index*48+32)));
    Blur b_8 = ConstructBlur(asfloat(blurs.Load4(s_3.owner.x*144+0)), asfloat(blurs.Load4(s_3.owner.x*144+16)), asfloat(blurs.Load4(s_3.owner.x*144+32)), asfloat(blurs.Load4(s_3.owner.x*144+48)), asuint(blurs.Load4(s_3.owner.x*144+64)), asfloat(blurs.Load4(s_3.owner.x*144+80)), asfloat(blurs.Load4(s_3.owner.x*144+96)), asfloat(blurs.Load4(s_3.owner.x*144+112)), asfloat(blurs.Load4(s_3.owner.x*144+128)));
    int f = naga_f2i32(s_3.region.z);
    int2 start_1 = asint(asuint(naga_f2i32(s_3.region.xy)) + asuint(asint(asuint(asint(asuint(naga_f2i32(v.p.xy)) - asuint(naga_f2i32(s_3.atlas.xy)))) * asuint(f))));
    int2 lo_1 = naga_f2i32(b_8.area.xy);
    int2 hi_1 = naga_f2i32(b_8.area.zw);
    if ((f > int(1))) {
        local = all((start_1 >= lo_1));
    } else {
        local = false;
    }
    bool _e41 = local;
    if (_e41) {
        local_1 = all((asint(asuint(start_1) + asuint((f).xx)) <= hi_1));
    } else {
        local_1 = false;
    }
    bool _e49 = local_1;
    if (_e49) {
        float2 size_2 = float2(NagaDimensions2D(source));
        switch(f) {
            case 2: {
                float4 _e53 = sum;
                const float4 _e56 = tap(start_1, int(0), int(0), size_2);
                sum = (_e53 + _e56);
                break;
            }
            case 4: {
                float4 _e58 = sum;
                const float4 _e61 = tap(start_1, int(0), int(0), size_2);
                sum = (_e58 + _e61);
                float4 _e63 = sum;
                const float4 _e66 = tap(start_1, int(2), int(0), size_2);
                sum = (_e63 + _e66);
                float4 _e68 = sum;
                const float4 _e71 = tap(start_1, int(0), int(2), size_2);
                sum = (_e68 + _e71);
                float4 _e73 = sum;
                const float4 _e76 = tap(start_1, int(2), int(2), size_2);
                sum = (_e73 + _e76);
                break;
            }
            case 8: {
                int2 m_3 = asint(asuint(int(2)) * asuint(naga_f2i32(v.p.xy)));
                float4 _e83 = sum;
                float4 _e86 = original.Load(int3(m_3, int(0)));
                sum = (_e83 + _e86);
                float4 _e88 = sum;
                float4 _e95 = original.Load(int3(asint(asuint(m_3) + asuint(int2(int(1), int(0)))), int(0)));
                sum = (_e88 + _e95);
                float4 _e97 = sum;
                float4 _e104 = original.Load(int3(asint(asuint(m_3) + asuint(int2(int(0), int(1)))), int(0)));
                sum = (_e97 + _e104);
                float4 _e106 = sum;
                float4 _e113 = original.Load(int3(asint(asuint(m_3) + asuint(int2(int(1), int(1)))), int(0)));
                sum = (_e106 + _e113);
                break;
            }
            default: {
                uint2 loop_bound_3 = uint2(4294967295u, 4294967295u);
                bool loop_init_3 = true;
                while(true) {
                    if (all(loop_bound_3 == uint2(0u, 0u))) { break; }
                    loop_bound_3 -= uint2(loop_bound_3.y == 0u, 1u);
                    if (!loop_init_3) {
                        int _e131 = y;
                        y = asint(asuint(_e131) + asuint(int(2)));
                    }
                    loop_init_3 = false;
                    int _e117 = y;
                    if ((_e117 < f)) {
                    } else {
                        break;
                    }
                    {
                        x = int(0);
                        uint2 loop_bound_4 = uint2(4294967295u, 4294967295u);
                        bool loop_init_4 = true;
                        while(true) {
                            if (all(loop_bound_4 == uint2(0u, 0u))) { break; }
                            loop_bound_4 -= uint2(loop_bound_4.y == 0u, 1u);
                            if (!loop_init_4) {
                                int _e128 = x;
                                x = asint(asuint(_e128) + asuint(int(2)));
                            }
                            loop_init_4 = false;
                            int _e121 = x;
                            if ((_e121 < f)) {
                            } else {
                                break;
                            }
                            {
                                float4 _e123 = sum;
                                int _e124 = x;
                                int _e125 = y;
                                const float4 _e126 = tap(start_1, _e124, _e125, size_2);
                                sum = (_e123 + _e126);
                            }
                        }
                    }
                }
                break;
            }
        }
        float4 _e134 = sum;
        return ((_e134 * 4.0) / (float(asint(asuint(f) * asuint(f)))).xxxx);
    }
    uint2 loop_bound_5 = uint2(4294967295u, 4294967295u);
    bool loop_init_5 = true;
    while(true) {
        if (all(loop_bound_5 == uint2(0u, 0u))) { break; }
        loop_bound_5 -= uint2(loop_bound_5.y == 0u, 1u);
        if (!loop_init_5) {
            int _e163 = y_1;
            y_1 = asint(asuint(_e163) + asuint(int(1)));
        }
        loop_init_5 = false;
        int _e143 = y_1;
        if ((_e143 < f)) {
        } else {
            break;
        }
        {
            x_1 = int(0);
            uint2 loop_bound_6 = uint2(4294967295u, 4294967295u);
            bool loop_init_6 = true;
            while(true) {
                if (all(loop_bound_6 == uint2(0u, 0u))) { break; }
                loop_bound_6 -= uint2(loop_bound_6.y == 0u, 1u);
                if (!loop_init_6) {
                    int _e160 = x_1;
                    x_1 = asint(asuint(_e160) + asuint(int(1)));
                }
                loop_init_6 = false;
                int _e147 = x_1;
                if ((_e147 < f)) {
                } else {
                    break;
                }
                {
                    float4 _e149 = sum;
                    int _e151 = x_1;
                    int _e152 = y_1;
                    const int2 _e155 = mirrored(asint(asuint(start_1) + asuint(int2(_e151, _e152))), lo_1, hi_1);
                    float4 _e157 = source.Load(int3(_e155, int(0)));
                    sum = (_e149 + _e157);
                }
            }
        }
    }
    float4 _e165 = sum;
    return (_e165 / (float(asint(asuint(f) * asuint(f)))).xxxx);
}

float4 fs_reduce4_(FragmentInput_fs_reduce4_ fragmentinput_fs_reduce4_) : SV_Target0
{
    Vertex v_1 = { fragmentinput_fs_reduce4_.p_10, fragmentinput_fs_reduce4_.index_3 };
    float4 sum_1 = (0.0).xxxx;

    Slot s_4 = ConstructSlot(asfloat(slots.Load4(v_1.index*48+0)), asfloat(slots.Load4(v_1.index*48+16)), asuint(slots.Load4(v_1.index*48+32)));
    int2 start_2 = asint(asuint(naga_f2i32(s_4.region.xy)) + asuint(asint(asuint(asint(asuint(naga_f2i32(v_1.p.xy)) - asuint(asint(asuint(int(2)) * asuint(naga_f2i32(s_4.atlas.xy)))))) * asuint(int(4)))));
    float2 size_3 = float2(NagaDimensions2D(source));
    float4 _e26 = sum_1;
    const float4 _e29 = tap(start_2, int(0), int(0), size_3);
    sum_1 = (_e26 + _e29);
    float4 _e31 = sum_1;
    const float4 _e34 = tap(start_2, int(2), int(0), size_3);
    sum_1 = (_e31 + _e34);
    float4 _e36 = sum_1;
    const float4 _e39 = tap(start_2, int(0), int(2), size_3);
    sum_1 = (_e36 + _e39);
    float4 _e41 = sum_1;
    const float4 _e44 = tap(start_2, int(2), int(2), size_3);
    sum_1 = (_e41 + _e44);
    float4 _e46 = sum_1;
    return _e46;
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
    const float4 _e7 = composite(_e4, v_4.p, true);
    return _e7;
}

float4 fs_plain(FragmentInput_fs_plain fragmentinput_fs_plain) : SV_Target0
{
    Vertex v_5 = { fragmentinput_fs_plain.p_14, fragmentinput_fs_plain.index_7 };
    Blur _e4 = ConstructBlur(asfloat(blurs.Load4(v_5.index*144+0)), asfloat(blurs.Load4(v_5.index*144+16)), asfloat(blurs.Load4(v_5.index*144+32)), asfloat(blurs.Load4(v_5.index*144+48)), asuint(blurs.Load4(v_5.index*144+64)), asfloat(blurs.Load4(v_5.index*144+80)), asfloat(blurs.Load4(v_5.index*144+96)), asfloat(blurs.Load4(v_5.index*144+112)), asfloat(blurs.Load4(v_5.index*144+128)));
    const float4 _e7 = composite(_e4, v_5.p, false);
    return _e7;
}

Both ConstructBoth(float4 arg0, float4 arg1) {
    Both ret = (Both)0;
    ret.retained = arg0;
    ret.drawable = arg1;
    return ret;
}

Both fs_both(FragmentInput_fs_both fragmentinput_fs_both)
{
    Vertex v_6 = { fragmentinput_fs_both.p_15, fragmentinput_fs_both.index_8 };
    Blur _e4 = ConstructBlur(asfloat(blurs.Load4(v_6.index*144+0)), asfloat(blurs.Load4(v_6.index*144+16)), asfloat(blurs.Load4(v_6.index*144+32)), asfloat(blurs.Load4(v_6.index*144+48)), asuint(blurs.Load4(v_6.index*144+64)), asfloat(blurs.Load4(v_6.index*144+80)), asfloat(blurs.Load4(v_6.index*144+96)), asfloat(blurs.Load4(v_6.index*144+112)), asfloat(blurs.Load4(v_6.index*144+128)));
    const float4 _e7 = composite(_e4, v_6.p, true);
    const Both both = ConstructBoth(_e7, _e7);
    return both;
}

Both fs_both_plain(FragmentInput_fs_both_plain fragmentinput_fs_both_plain)
{
    Vertex v_7 = { fragmentinput_fs_both_plain.p_16, fragmentinput_fs_both_plain.index_9 };
    Blur _e4 = ConstructBlur(asfloat(blurs.Load4(v_7.index*144+0)), asfloat(blurs.Load4(v_7.index*144+16)), asfloat(blurs.Load4(v_7.index*144+32)), asfloat(blurs.Load4(v_7.index*144+48)), asuint(blurs.Load4(v_7.index*144+64)), asfloat(blurs.Load4(v_7.index*144+80)), asfloat(blurs.Load4(v_7.index*144+96)), asfloat(blurs.Load4(v_7.index*144+112)), asfloat(blurs.Load4(v_7.index*144+128)));
    const float4 _e7 = composite(_e4, v_7.p, false);
    const Both both_1 = ConstructBoth(_e7, _e7);
    return both_1;
}

Mixed fs_mix(FragmentInput_fs_mix fragmentinput_fs_mix)
{
    Vertex v_8 = { fragmentinput_fs_mix.p_17, fragmentinput_fs_mix.index_10 };
    Blur _e4 = ConstructBlur(asfloat(blurs.Load4(v_8.index*144+0)), asfloat(blurs.Load4(v_8.index*144+16)), asfloat(blurs.Load4(v_8.index*144+32)), asfloat(blurs.Load4(v_8.index*144+48)), asuint(blurs.Load4(v_8.index*144+64)), asfloat(blurs.Load4(v_8.index*144+80)), asfloat(blurs.Load4(v_8.index*144+96)), asfloat(blurs.Load4(v_8.index*144+112)), asfloat(blurs.Load4(v_8.index*144+128)));
    const Mixed _e8 = mixed(_e4, v_8.p.xy, true);
    const Mixed mixed_2 = _e8;
    return mixed_2;
}

Mixed fs_mix_plain(FragmentInput_fs_mix_plain fragmentinput_fs_mix_plain)
{
    Vertex v_9 = { fragmentinput_fs_mix_plain.p_18, fragmentinput_fs_mix_plain.index_11 };
    Blur _e4 = ConstructBlur(asfloat(blurs.Load4(v_9.index*144+0)), asfloat(blurs.Load4(v_9.index*144+16)), asfloat(blurs.Load4(v_9.index*144+32)), asfloat(blurs.Load4(v_9.index*144+48)), asuint(blurs.Load4(v_9.index*144+64)), asfloat(blurs.Load4(v_9.index*144+80)), asfloat(blurs.Load4(v_9.index*144+96)), asfloat(blurs.Load4(v_9.index*144+112)), asfloat(blurs.Load4(v_9.index*144+128)));
    const Mixed _e8 = mixed(_e4, v_9.p.xy, false);
    const Mixed mixed_3 = _e8;
    return mixed_3;
}
