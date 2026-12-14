// A drop shadow under its layer faded as one with it (CSS's `opacity` on a
// group, `Shading::ShadowUnder`), appended to draw.wgsl as a pipeline of its
// own, compiled when such a shadow first draws: the quad shader every other
// draw runs carries none of it.
//
// CSS fades the layer over its shadow: α(C + S(1 - a)), C the content, S the
// shadow, a the content's alpha. Drawn apart, the shadow first and the
// content over it, the shadow takes (1 - a)/(1 - αa) of itself for the same
// pixels: none of it under opaque content, all of it where there is none.
//
// The shadow's quad samples its slot of the effect atlas (`uv`); its layer's
// content has a slot there too. `color.x` is the content's texels per the
// shadow's, `color.yz` where the shadow's texel 0 falls in the content's
// (atlas texels), `mask.y` the opacity, `mask.zw` the content's first texel
// and its size, each `x * 4096 + y`. White, the rest as the shadow's own.
fn unpacked(packed:f32)->vec2<f32> {
 let x=floor(packed/4096.);
 return vec2(x,packed-x*4096.);
}
@fragment fn zgx_shadow_under(input:Out)->@location(0) vec4<f32> {
 var v=input;
 let dims=vec2<f32>(textureDimensions(atlas));
 let shadow=textureSample(atlas,tex_sampler,v.uv);
 let at=v.uv*dims*v.color.x+v.color.yz;
 let start=unpacked(v.mask.z);
 let inside=all(at>=start)&&all(at<=start+unpacked(v.mask.w));
 let a=select(0.,textureSampleLevel(atlas,tex_sampler,at/dims,0.).a,inside);
 let opacity=v.mask.y;
 let share=(1.-a)/max(1.-opacity*a,1e-4);
 v.color=vec4(1.,1.,1.,v.color.a);
 v.mask=vec4(v.mask.x,0.,0.,0.);
 return shade_texel(v,shadow*share,true,true);
}
