struct Vertex { @location(0) rect:vec4<f32>, @location(1) uv:vec4<f32>, @location(2) color:vec4<f32>, @location(3) fade:vec4<f32>, @location(4) options:vec4<f32>, @location(5) shape:vec4<f32>, @location(6) border:vec4<f32>, @location(7) mask:vec4<f32> }
// Only `uv` and `point` vary across a quad; the rest are per-quad constants.
// Flat, they cost nothing per pixel (a software rasterizer interpolates every
// smooth varying for every pixel it shades).
struct Out { @builtin(position) position:vec4<f32>, @location(0) uv:vec2<f32>, @location(1) @interpolate(flat) color:vec4<f32>, @location(2) point:vec2<f32>, @location(3) @interpolate(flat) fade:vec4<f32>, @location(4) @interpolate(flat) options:vec4<f32>, @location(5) @interpolate(flat) shape:vec4<f32>, @location(6) @interpolate(flat) border:vec4<f32>, @location(7) @interpolate(flat) mask:vec4<f32> }
// How much a glyph mask's coverage firms below 2x (`FIRM_GLYPH`), as
// DirectWrite's enhanced contrast has it, by how light the text is: a one-pixel
// edge blends to a faint grey on a dark ground, thin beside the system's text,
// where near-black text on white reads as it is. Worked out once a quad.
fn firmness(options_y:f32, text:vec3<f32>)->f32 {
 if options_y<1.1||options_y>1.5 {return 0.;}
 return saturate(dot(text,vec3(.2126,.7152,.0722))*2.);
}
// Its curve: `a*(k+1)/(a*k+1)` to within 0.03 of coverage, the same on average,
// with no division: a software rasterizer runs this for every glyph's every
// pixel.
fn firm(a:f32, k:f32)->f32 {return a+k*.67*a*(1.-a);}
// Group 1: one immutable buffer per viewport size, so layers never rewrite it.
@group(1) @binding(0) var<uniform> viewport:vec4<f32>;
@group(0) @binding(1) var atlas:texture_2d<f32>;
// A clip region quads share (`mask.x`: its index plus one, 0 for none): up
// to two rounded boxes (x, y, width, height; a negative width for none)
// with their radii (top-left, top-right, bottom-right, bottom-left), cut
// with antialiased corners; and a box (x0, y0, x1, y1) whose content fades
// out over bands at its edges (top, right, bottom, left), quadratically, as
// Zeron fades transcript edges. Logical units of the target, where the
// pixel is on screen (a transformed quad's `point` is its own).
// `color0..2` (`tint.x` on): its colour filters as rows of an affine map
// of straight RGB (brightness, contrast, saturate), applied as the colour
// is written. `tint.y`, `tint.z`: the rounded boxes' feathers, how far
// inside their edges their content fades out from (0: cut at the edge).
// `tint.w`: a second fade's region (index plus one; 0 for none), the next
// fading ancestor's out, multiplied in (nested fades apply the nearest two).
struct Region { round0:vec4<f32>, radii0:vec4<f32>, round1:vec4<f32>, radii1:vec4<f32>, fade_box:vec4<f32>, fade:vec4<f32>, color0:vec4<f32>, color1:vec4<f32>, color2:vec4<f32>, tint:vec4<f32> }
@group(1) @binding(1) var<storage, read> regions:array<Region>;
fn rounded(b:vec4<f32>, r:vec4<f32>, feather:f32, p:vec2<f32>)->f32 {
 if b.z<0. {return 1.;}
 let half=b.zw*.5; let q=p-b.xy-half;
 let radius=select(select(r.w,r.z,q.x>0.),select(r.x,r.y,q.x>0.),q.y<0.);
 let d=abs(q)-half+vec2(radius); let sdf=length(max(d,vec2f()))+min(max(d.x,d.y),0.)-radius;
 if feather>0. {let t=saturate(-sdf/feather); return t*t*(3.-2.*t);}
 return saturate(.5-sdf*viewport.z);
}
// `premultiplied` through region `index`'s colour filters, if any.
fn tinted(index:f32, premultiplied:vec4<f32>)->vec4<f32> {
 if index<.5 {return premultiplied;}
 let g=regions[u32(index)-1u];
 if g.tint.x<.5 || premultiplied.a<=0. {return premultiplied;}
 let c=vec4(premultiplied.rgb/premultiplied.a,1.);
 let rgb=saturate(vec3(dot(g.color0,c),dot(g.color1,c),dot(g.color2,c)));
 return vec4(rgb*premultiplied.a,premultiplied.a);
}
fn region(index:f32, position:vec2<f32>)->f32 {
 let g=regions[u32(index)-1u]; let p=position/viewport.z;
 var k=rounded(g.round0,g.radii0,g.tint.y,p)*rounded(g.round1,g.radii1,g.tint.z,p);
 k*=faded(g.fade_box,g.fade,p);
 // Under a second fade (`tint.w`: its record's index plus one), its too.
 if g.tint.w>.5 {let o=regions[u32(g.tint.w)-1u]; k*=faded(o.fade_box,o.fade,p);}
 return k;
}
// Each edge's band eases in (smoothstep): level at both ends, so its inner
// end meets the content without a line (t², still rising there at slope 2,
// showed one).
fn faded(b:vec4<f32>, f:vec4<f32>, p:vec2<f32>)->f32 {
 // (The four edges a lane each, as one: fewer expressions to compile.)
 let t=saturate(vec4(p.y-b.y,b.z-p.x,b.w-p.y,p.x-b.x)/f);
 let k=select(vec4(1.),t*t*(3.-2.*t),f>vec4f());
 return k.x*k.y*k.z*k.w;
}
@group(0) @binding(2) var tex_sampler:sampler;
// The mip level Chrome samples a picture drawn smaller than its texture
// at: cc's level L, its largest halving still covering the draw, then the
// GPU's trilinear sample of that upload, biased half a level down, so
// past 1/sqrt(2) of L partly the next (`GpuRenderer::mip_image`). As one
// texture's levels: L plus what of the fraction lies past a half. One
// level (every texture but a picture drawn at several sizes): its own.
fn chrome_lod(uv:vec2<f32>)->f32 {
  let size=vec2<f32>(textureDimensions(atlas));
  let raw=log2(max(max(length(dpdx(uv*size)),length(dpdy(uv*size))),1e-6));
  let level=floor(raw);
  return level+max(raw-level-.5,0.);
}
@vertex fn vs(v:Vertex,@builtin(vertex_index) i:u32)->Out {
 // A quad is a four-vertex strip, (0,0) (1,0) (0,1) (1,1): its two
 // triangles with two fewer vertex invocations than a list. Corners come
 // from the index's bits: a runtime index into a local array makes Metal
 // reserve per-thread scratch memory for every thread the GPU can run.
 let corner=vec2(f32(i&1u),f32(i>>1u));
 var p=v.rect.xy+corner*v.rect.zw;
 // A box shaded by its distance (`shape.w`), not transformed, whose outer
 // edge lies between device pixels (moved a fraction, or in a layer whose
 // texels fall between its points): out to the pixel it touches, which its
 // distance covers in part, as Skia's coverage does. Its quad ended where
 // the box does, and the far side's partial pixel, its centre past that,
 // was never drawn. Its texture, if any, keeps its place.
 var along=corner;
 if v.options.z<0.5 && v.shape.w>0.5 {
   let s=viewport.z;
   let out=select(select(p,ceil(p*s-1e-3)/s,p==v.fade.xy+v.fade.zw),floor(p*s+1e-3)/s,p==v.fade.xy);
   along=select(corner,(out-v.rect.xy)/v.rect.zw,out!=p);
   p=out;
 }
 var position=p;
 if v.options.z>0.5 {position=vec2(dot(v.shape.xy,p)+v.border.x,dot(v.shape.zw,p)+v.border.y);}
 // In perspective (`options.z` 2) the corner divides by w, which the GPU
 // does after interpolating, so `uv` and `point` stay true across the quad.
 // Its constant is 1 less `options.w` (-1 where the plane's origin is
 // behind the eye, though the quad isn't).
 var w=1.;
 if v.options.z>1.5 {w=max(dot(v.border.zw,p)+1.-v.options.w,1e-4);}
 return Out(vec4(position.x/viewport.x*2.-w,w-position.y/viewport.y*2.,0.,w),v.uv.xy+along*v.uv.zw,v.color,p,v.fade,v.options,v.shape,v.border,v.mask);
}
// A box shadow's share outside its box, as CSS paints outer shadows
// (one less the box's antialiased cover): `uv` holds the shadow's offset,
// `mask.y` its spread and `shape.x` the box's radius where the spread took
// a corner's off wholly (elsewhere the shadow's, `border`, less the
// spread). A big box's interior isn't drawn at all (`push_shadow`).
fn shadow_outside(v:Out)->f32 {
 let spread=v.mask.y;
 let box=vec4(v.fade.xy-v.uv+vec2(spread),v.fade.zw-vec2(2.*spread));
 let radii=select(vec4(v.shape.x),v.border-vec4(spread),v.border>vec4f());
 return 1.-rounded(box,radii,0.,v.point);
}
fn shade(input:Out)->vec4<f32> { return shade_texel(input,vec4f(),false,true); }
// Where `at` (a pixel's centre, device pixels) lies from the middle of
// `box` (logical), in logical units: the box's middle on a 64th of a device
// pixel, so a box moved by whole pixels gives what it gave.
fn centred(at:vec2<f32>, box:vec4<f32>)->vec2<f32> {
 return (at-round((box.xy+box.zw*.5)*viewport.z*64.)/64.)/viewport.z;
}
// `shade` with the texel `given` when `has_texel` (image_effects.wgsl's,
// which works it out), rather than sampled at `uv`; a shadow's corner tiles
// when `tiles` (`fs_plain` reads none).
fn shade_texel(input:Out, given:vec4<f32>, has_texel:bool, tiles:bool)->vec4<f32> {
 // Where the pixel is, in logical units: from its own position, so a quad
 // drawn in pieces (`push_panel`) shades every pixel as the whole would. A
 // transformed quad keeps its interpolated, untransformed position.
 var v=input;
 if v.options.z<0.5 {v.point=v.position.xy/viewport.z;}
 var color=v.color;
 if v.options.z<0.5 && (v.shape.w>0.5 || v.shape.z>0.) {
   // From the pixel's own centre in device pixels (exact) to the box's,
   // on a 64th of a pixel: moved by whole pixels, the same numbers.
   let c=centred(v.position.xy,v.fade); let right=c.x>0.; let bottom=c.y>0.;
   var corner=v.shape.x;
   if v.options.w>0.5 {
     corner=select(select(v.border.x,v.border.y,right),select(v.border.w,v.border.z,right),bottom);
   }
   let radius=clamp(corner,0.,min(v.fade.z,v.fade.w)*0.5);
   let q=abs(c)-(v.fade.zw*0.5-vec2(radius));
   // A box shadow (`shape.z` its sigma) with corner tiles (`shape.y`, their
   // side in texels less one, `options.xy` their place, negated: lib.rs's
   // `shadow_tile`): its box blurred, as
   // Chrome's is, read from the pixel's corner's tile in the atlas
   // (`decoration::shadow_tile`, in 65,535ths: high byte in alpha, low in
   // green). A tile spans four sigmas outside its corner's two sides to its
   // radius and four sigmas in, read bilinear; clamped to it, a pixel
   // farther along a side reads that side's blur, and one farther in, the
   // whole cover. Only for a box wide and tall enough that no farther side
   // or other corner reaches into a tile (`decoration::shadow_tile_side`);
   // `decoration::shadow_tiled` reads the same.
   if tiles && v.shape.y>0. && v.shape.z>0. && v.shape.w<1.5 {color.a*=shadow_outside(v)*dot(textureSampleLevel(atlas,tex_sampler,(vec2(f32(right),f32(bottom))*(v.shape.y+1.)+saturate((vec2(radius+4.*v.shape.z)-q)/(radius+8.*v.shape.z))*v.shape.y-v.options.xy)/vec2<f32>(textureDimensions(atlas)),0.).ag,vec2(.99610895,.0038910506));} else {
   let outside=max(q,vec2f());
   let reach=length(outside);
   let distance=reach+min(max(q.x,q.y),0.)-radius;
   // Its slopes a device pixel across and down, from its gradient: what
   // fine derivatives estimate, the same at every pixel (they difference
   // with the neighbour in the pixel's 2×2 block, so a corner moved by an
   // odd number of pixels shaded otherwise, and a scroll's copy of it
   // differed from it drawn where it went). A ramp (`aa`, below) spans
   // them, at least half a logical pixel up to 2x and one device pixel
   // past it, as Skia's coverage: half a logical pixel on a 3x screen, or
   // in a layer magnified past 2x, spread an edge on whole pixels over a
   // pixel and a half.
   let gradient=select(select(vec2(0.,1.),vec2(1.,0.),q.x>q.y),outside/max(reach,1e-20),reach>0.);
   let slope=gradient/viewport.z;
   if v.shape.y<0. {
     // A ring (a border alone, `ring_quad`): side widths (top, right,
     // bottom, left) packed two to a lane in 16ths of a pixel; inside, the
     // box inset by them, its corners as much rounder as they are thinner.
     let a=u32(v.shape.x); let b=u32(v.shape.z);
     let sides=vec4(f32(a&4095u),f32(a>>12u),f32(b&4095u),f32(b>>12u))/16.;
     let across=select(sides.w,sides.y,right); let down=select(sides.x,sides.z,bottom);
     let box=vec4(v.fade.xy+sides.wx,max(v.fade.zw-sides.wx-sides.yz,vec2f()));
     let inner_radius=clamp(radius-(across+down)*0.5,0.,min(box.z,box.w)*0.5);
     let iq=abs(centred(v.position.xy,box))-(box.zw*0.5-vec2(inner_radius));
     let inside=length(max(iq,vec2f()))+min(max(iq.x,iq.y),0.)-inner_radius;
     // Its slopes (above), each pixel's own: Direct3D's `fwidth` is
     // coarse, one per 2×2 block, and softened rounded rings (a pixel 1.4 px
     // inside a 4 px border came out 94% covered). Their sum is a device
     // pixel or more (the gradient a unit vector): half a logical pixel or
     // more up to 2x, so no floor (as `CALayer`'s, a pixel across its
     // gradient). Every expression here costs each module compiled with
     // draw.wgsl naga's time: a floor of min(0.5, 1/scale) cost 0.5% of a
     // frame with layer effects.
     let aa=slope.x+slope.y;
     let hollow=select(0.,saturate(0.5-inside/aa),box.z>0.&&box.w>0.);
     color.a*=max(saturate(0.5-distance/aa)-hollow,0.);
   } else if v.shape.z>0. {
     // A box shadow (`shape.z` its sigma, half the CSS blur): only outside
     // its box, as CSS's (`shadow_outside`), but a continuous corner's, not
     // CSS's, under it too.
     if v.shape.w<1.5 {color.a*=shadow_outside(v);}
     // The box blurred covers 0.5·erfc(d/(sigma·√2)) at signed distance d,
     // half at its edge (not full: that read as a hard, dark band): exact
     // along a side, but not round a rounded corner.
     let x=distance/(v.shape.z*1.41421356);
     let x2=x*x;
     let e=sign(x)*sqrt(1.-exp(-x2*(1.27323954+0.147*x2)/(1.+0.147*x2)));
     color.a*=0.5-0.5*e;
   }
   // A square box's corner on whole pixels is covered as its edges are:
   // `fwidth` (the slopes' sum) adds both axes' there when the pixel's 2×2
   // block reaches outside (a corner at an odd pixel), and shaded 3/4 what
   // the basic shader draws whole, so a box's pixels hung on its batch.
   else {let dx=slope.x;let dy=slope.y;let aa=max(select(dx+dy,max(dx,dy),radius<=0.),min(0.5,1./viewport.z));let outer=saturate(0.5-distance/aa);let inner=saturate(0.5-(distance+v.shape.y)/aa);let ba=v.border.a*(outer-inner);let fa=color.a*(outer-ba);let alpha=ba+fa;let rgb=select(vec3f(),(v.border.rgb*ba+color.rgb*fa)/max(alpha,0.00001),alpha>0.);color=vec4(rgb,alpha);}
   }
 }

 // Premultiplied texels carry their alpha already: the colour stays
 // premultiplied from here (`basic`'s product), scaled by whatever later
 // scales alpha, rather than divided by it and multiplied back.
 var premultiplied=false; var rgb=vec3f(); var scale=1.;
 if v.options.y>0.5 {
   var tex=given; if !has_texel {tex=textureSampleLevel(atlas,tex_sampler,v.uv,chrome_lod(v.uv));}
   if v.options.y>1.5 {premultiplied=true; rgb=color.rgb*tex.rgb*color.a; color.a=color.a*tex.a;}
   else {color=vec4(color.rgb*tex.rgb,color.a*firm(tex.a,firmness(v.options.y,color.rgb)));}
 }
 if v.options.x>0. {let distance=min(v.point-v.fade.xy,v.fade.xy+v.fade.zw-v.point); let f=saturate(min(distance.x,distance.y)/v.options.x); color.a*=f; scale*=f;}
 // Rounded clips and `fade_edges` around it (see `Region`).
 if v.mask.x>.5 {let k=region(v.mask.x,v.position.xy); color.a*=k; scale*=k;}
 return tinted(v.mask.x,select(vec4(color.rgb*color.a,color.a),vec4(rgb*scale,color.a),premultiplied));
}
// Single-pass presentation: the same colour to the retained target and the drawable.
struct Both { @location(0) retained:vec4<f32>, @location(1) drawable:vec4<f32> }
// The quad pipelines' own stages from here: the modules built on this one
// (shader fills, layer shaders, polylines, image effects) leave them out
// (`DRAW_SHARED`), as naga would parse them in each.
@fragment fn fs(v:Out)->@location(0) vec4<f32> { return shade(v); }
// `fs` but a box shadow's corner tiles, which it reads as blurred as the
// shadow's sigma (`tiles` false: the compiler leaves their code out). Code a
// fragment shader holds slows every pixel it shades, taken or not (the
// tiles' cost every full quad 2 to 4% of the GPU's time): `Shading::Plain`
// draws with this, a tiled shadow's quads with `fs` (`Shading::Full`).
@fragment fn fs_plain(v:Out)->@location(0) vec4<f32> { return shade_texel(v,vec4f(),false,false); }
@fragment fn fs_both(v:Out)->Both { let c=shade(v); return Both(c,c); }
// Plain quads (no corners, borders, shadows, fades, regions or transforms):
// most text and backgrounds. A software rasterizer runs a fragment shader on
// the CPU for every pixel, and every branch of `shade` with it, so these use
// this one where drawing is split (see `push_draw`). Same results as `shade`.
// `texture`: 0 for a flat colour, 1 for straight-alpha samples (glyphs), 2
// for premultiplied ones (icons, images), as `options.y`.
struct Basic { @builtin(position) position:vec4<f32>, @location(0) uv:vec2<f32>, @location(1) @interpolate(flat) color:vec4<f32>, @location(2) @interpolate(flat) texture:f32, @location(3) @interpolate(flat) firmness:f32 }
@vertex fn vs_basic(@location(0) rect:vec4<f32>,@location(1) uv:vec4<f32>,@location(2) color:vec4<f32>,@location(4) options:vec4<f32>,@builtin(vertex_index) i:u32)->Basic {
 let corner=vec2(f32(i&1u),f32(i>>1u));
 let p=rect.xy+corner*rect.zw;
 var o:Basic; o.position=vec4(p.x/viewport.x*2.-1.,1.-p.y/viewport.y*2.,0.,1.);o.uv=uv.xy+corner*uv.zw;o.color=color;o.texture=options.y;o.firmness=firmness(options.y,color.rgb);return o;
}
// Straight samples: colour.rgb * tex.rgb * (colour.a * tex.a). Premultiplied
// ones already carry tex.a in tex.rgb: colour.rgb * tex.rgb * colour.a.
fn basic(v:Basic)->vec4<f32> {
 if v.texture>0.5 {let tex=textureSampleLevel(atlas,tex_sampler,v.uv,chrome_lod(v.uv)); let a=v.color.a*firm(tex.a,v.firmness); return vec4(v.color.rgb*tex.rgb*select(a,v.color.a,v.texture>1.5),a);}
 return vec4(v.color.rgb*v.color.a,v.color.a);
}
@fragment fn fs_basic(v:Basic)->@location(0) vec4<f32> { return basic(v); }
@fragment fn fs_basic_both(v:Basic)->Both { let c=basic(v); return Both(c,c); }
