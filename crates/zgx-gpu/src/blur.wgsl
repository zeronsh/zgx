// Backdrop filters, a batch at a time. A filter's area (its visible pixels:
// x0, y0, x1, y1) is blurred at one or more levels, each a slot of a shared
// atlas holding the area, or the part of it the level serves, shrunk by
// about a power of two and blurred separably at that size: each sigma blurs
// where it spans at most 4 texels, as Skia's does (more past an eighth of
// the size; `backdrop_factor`), so a wide blur costs about what a narrow
// one does. A whole area shrinks as Skia shrinks a backdrop (`skia_grid`):
// to whole texels about its centre, each a bilinear sample of the halving
// before.
// With an edge fade, sigma ramps from 0 at the bounds' edges to full `fade`
// px inside them, quadratically (as `fade_edges` fades content), so the blur
// sets in gently: levels halve sigma down to 2 px, and each pixel blends
// the two levels around its own sigma (below the last, the backdrop as it
// is), a progressive blur rather than the sharp backdrop crossfaded into a
// blurred one.
// Like CSS backdrop filters, samples never leave the area (mirrored at its
// edges): content outside a frosted panel does not bleed into its edge, and
// changes there never make it re-blur. `shape`: corner radii (top-left,
// top-right, bottom-right, bottom-left); a rounded panel blurs only inside
// its curve, antialiased over one pixel.
// `round0`, `radii0`, `round1`, `radii1`: the rounded clips around it, as a
// box (x, y, width, height; negative width, none) and its radii, in px: they cut
// it along their curves, as they cut what's painted.
// `effect`: opacity, fade, sigma (px), and the last level's sigma. `slots`:
// the first level's slot, the number of levels, and the slot holding the
// area's original pixels (where mixed over a copy).
struct Blur { bounds:vec4<f32>, effect:vec4<f32>, area:vec4<f32>, shape:vec4<f32>, slots:vec4<u32>, round0:vec4<f32>, radii0:vec4<f32>, round1:vec4<f32>, radii1:vec4<f32> }
// `atlas`: the slot's texels (x, y, width, height); `region`: the target
// pixel its first texel starts at, and a texel's width and height in px;
// `owner.x`: its filter; `grid`: where the halvings' texels start (a corner
// of each), the factor (1, 2, 4 or 8), and sigma in px.
struct Slot { atlas:vec4<f32>, region:vec4<f32>, owner:vec4<u32>, grid:vec4<f32> }
@group(0) @binding(0) var source:texture_2d<f32>;
@group(0) @binding(1) var original:texture_2d<f32>;
@group(0) @binding(2) var<storage, read> blurs:array<Blur>;
@group(0) @binding(3) var<storage, read> slots:array<Slot>;
@group(0) @binding(4) var linear:sampler;
// A full-target triangle, scissored to a slot or an output; the instance
// picks the slot (filter passes) or the filter (drawing back).
struct Vertex { @builtin(position) p:vec4<f32>, @location(0) @interpolate(flat) index:u32 }
@vertex fn vs(@builtin(vertex_index) i:u32, @builtin(instance_index) index:u32)->Vertex{
 let p=vec2(f32((i<<1u)&2u),f32(i&2u))*2.-1.;return Vertex(vec4(p,0.,1.),index);
}
// Sigma at target pixel `p`.
fn sigma(b:Blur, p:vec2<f32>)->f32{
 if b.effect.y<=0.{return b.effect.z;}
 let d=min(p-b.bounds.xy,b.bounds.xy+b.bounds.zw-p);
 let t=clamp(min(d.x,d.y)/b.effect.y,0.,1.);
 return b.effect.z*t*t;
}
// A slot reaches as far past the area as its taps do; there its pixels are
// the area's mirrored at its edges (as Chrome mirrors a backdrop), so the
// blur's edge is the area's, not a texel's.
fn mirrored(x:vec2<i32>, lo:vec2<i32>, hi:vec2<i32>)->vec2<i32>{
 let m=select(x,2*lo-1-x,x<lo);return clamp(select(m,2*hi-1-m,m>=hi),lo,hi-1);
}
// The area's bilinear sample at target point `p`, as a texture's: the four
// pixels around it, mirrored where they leave the area.
// `a` to `b` and `c` to `d` by `t.x`, then the two by `t.y`, as `mix` weighs
// them: a bilinear sample's four texels. (A function of its own: naga
// resolves `mix`'s overloads at every call, a cost each app's start pays.)
// `a` to `b` by `t`, as `mix` weighs them (`mix` itself, its overloads
// resolved at every call, cost each app's start more than all else here).
fn lerp(a:vec4<f32>, b:vec4<f32>, t:f32)->vec4<f32>{return a*(1.-t)+b*t;}
fn bilerp(a:vec4<f32>, b:vec4<f32>, c:vec4<f32>, d:vec4<f32>, t:vec2<f32>)->vec4<f32>{
 return lerp(lerp(a,b,t.x),lerp(c,d,t.x),t.y);
}
// The area's pixel `c`, mirrored where it leaves the area.
fn texel(c:vec2<i32>, lo:vec2<i32>, hi:vec2<i32>)->vec4<f32>{return textureLoad(source,mirrored(c,lo,hi),0);}
// The halves' texel `at` (`fs_reduce4`'s).
fn halves(at:vec2<i32>)->vec4<f32>{return textureLoad(original,at,0);}
fn sampled(b:Blur, p:vec2<f32>)->vec4<f32>{
 let lo=vec2<i32>(b.area.xy);let hi=vec2<i32>(b.area.zw);
 let q=p-.5;let c=vec2<i32>(floor(q));
 if all(c>=lo)&&all(c+1<hi){
  return textureSampleLevel(source,linear,p/vec2<f32>(textureDimensions(source)),0.);
 }
 let t=q-floor(q);
 return bilerp(texel(c,lo,hi),texel(c+vec2i(1,0),lo,hi),texel(c+vec2i(0,1),lo,hi),texel(c+1,lo,hi),t);
}
// Texel `k` of the first halving (2 px a texel from the grid's corner):
// the area's sample at its centre.
fn half(b:Blur, s:Slot, k:vec2<f32>)->vec4<f32>{return sampled(b,s.grid.xy+2.*k+1.);}
// The second halving's first texel in a slot's halves: the one its first
// texel's samples start from.
fn quarter0(s:Slot)->vec2<f32>{return floor((s.region.xy-s.grid.xy)/4.);}
// Each texel: one bilinear sample of the step before at its centre, as
// Skia's draws do, halving to its factor (from the area at factor 2, the
// first halving's texels at 4, the second's, in the halves, at 8). On a
// grid of whole pixels from the same corner, the mean of each factor-wide
// square.
@fragment fn fs_reduce(v:Vertex)->@location(0) vec4<f32>{
 let s=slots[v.index];let b=blurs[s.owner.x];
 let p=s.region.xy+(v.p.xy-s.atlas.xy)*s.region.zw;
 switch i32(s.grid.z) {
  case 1 { return texel(vec2<i32>(floor(p)),vec2<i32>(b.area.xy),vec2<i32>(b.area.zw)); }
  case 2 { return sampled(b,p); }
  case 4 {
   let u=(p-s.grid.xy)/2.-.5;let k=floor(u);let t=u-k;
   return bilerp(half(b,s,k),half(b,s,k+vec2(1.,0.)),half(b,s,k+vec2(0.,1.)),half(b,s,k+1.),t);
  }
  default {
   // From `fs_reduce4`'s texels, held to the slot's place in the halves.
   let u=(p-s.grid.xy)/4.-.5;let k=floor(u);let t=u-k;
   let o=2*vec2<i32>(s.atlas.xy);let n=2*vec2<i32>(s.atlas.zw);
   let j=vec2<i32>(k-quarter0(s));
   let at=o+clamp(j,vec2i(0),n-1);let next=o+clamp(j+1,vec2i(0),n-1);
   return bilerp(halves(at),halves(vec2(next.x,at.y)),halves(vec2(at.x,next.y)),halves(next),t);
  }
 }
}
// A factor-8 reduce's first half, into the halves texture (rgba16f, as the
// atlas) at twice the slot's place: each texel one of the second halving's,
// the mean of the four first-halving texels it covers. Sixteen samples in
// flight in one shader held so many registers that Metal's driver kept
// 32 MB of scratch while it drew, and half as many threads waited on twice
// as many samples each.
@fragment fn fs_reduce4(v:Vertex)->@location(0) vec4<f32>{
 let s=slots[v.index];let b=blurs[s.owner.x];
 let k=2.*(quarter0(s)+floor(v.p.xy)-2.*s.atlas.xy);
 return (half(b,s,k)+half(b,s,k+vec2(1.,0.))+half(b,s,k+vec2(0.,1.))+half(b,s,k+1.))*.25;
}
// Texel `x` of `n`, mirrored at the edges (then held there, if the taps
// reach past a whole mirror image of a tiny slot).
fn mirror(x:i32, n:i32)->i32{
 let m=select(x,-1-x,x<0);return clamp(select(m,2*n-1-m,m>=n),0,n-1);
}
// One separable half in a slot: Gaussian weights by recurrence, q^(i*i),
// adjacent taps merged into one bilinear sample where both lie inside it.
fn along(v:Vertex, step:vec2<i32>)->vec4<f32>{
 let s=slots[v.index];let o=vec2<i32>(s.atlas.xy);let n=vec2<i32>(s.atlas.zw);
 let l=vec2<i32>(v.p.xy)-o;let st=s.grid.w/dot(s.region.zw,vec2<f32>(step));
 let r=i32(ceil(3.*st));let q=exp(-.5/(st*st));
 let at=dot(l,step);let extent=dot(n,step);
 let size=vec2<f32>(textureDimensions(source));let axis=vec2<f32>(step);
 var ratio=q;var w=1.;var sum=textureLoad(source,o+l,0);var total=1.;
 for(var i=1;i<=r;i+=2){
  w*=ratio;ratio*=q*q;let wa=w;
  w*=ratio;ratio*=q*q;let wb=select(0.,w,i<r);
  if at-i-1>=0&&at+i+1<extent{
   let offset=axis*(f32(i)+wb/(wa+wb));
   let center=vec2<f32>(o+l)+.5;
   sum+=(textureSampleLevel(source,linear,(center-offset)/size,0.)+textureSampleLevel(source,linear,(center+offset)/size,0.))*(wa+wb);
  }else{
   for(var k=0;k<2;k++){
    let j=i+k;let a=mirror(at-j,extent);let c=mirror(at+j,extent);
    let across=l-step*at;
    sum+=(textureLoad(source,o+across+step*a,0)+textureLoad(source,o+across+step*c,0))*select(wa,wb,k==1);
   }
  }
  total+=2.*(wa+wb);
 }
 return sum/total;
}
@fragment fn fs_across(v:Vertex)->@location(0) vec4<f32>{return along(v,vec2i(1,0));}
@fragment fn fs_down(v:Vertex)->@location(0) vec4<f32>{return along(v,vec2i(0,1));}
fn coverage(b:Blur, p:vec2<f32>)->f32{
 let half=b.bounds.zw*.5;let q=p-b.bounds.xy-half;
 let r=select(select(b.shape.w,b.shape.z,q.x>0.),select(b.shape.x,b.shape.y,q.x>0.),q.y<0.);
 if r<=0.{return 1.;}
 let d=abs(q)-half+vec2(r);let sdf=length(max(d,vec2(0.)))+min(max(d.x,d.y),0.)-r;
 return clamp(.5-sdf,0.,1.);
}
// How much of the blur replaces the original at `p`.
// How much of pixel `p` a rounded clip (x, y, width, height, and radii) keeps.
fn kept(box:vec4<f32>, radii:vec4<f32>, p:vec2<f32>)->f32{
 if box.z<0.{return 1.;}
 let half_size=box.zw*.5;let q=p-box.xy-half_size;
 let radius=select(select(radii.w,radii.z,q.x>0.),select(radii.x,radii.y,q.x>0.),q.y<0.);
 let d=abs(q)-half_size+vec2(radius);
 return clamp(.5-(length(max(d,vec2(0.)))+min(max(d.x,d.y),0.)-radius),0.,1.);
}
fn amount(b:Blur, p:vec2<f32>)->f32{return b.effect.x*coverage(b,p)*kept(b.round0,b.radii0,p)*kept(b.round1,b.radii1,p);}
// Level `k` at `p`, sampled up bilinearly inside its slot.
fn level(b:Blur, k:u32, p:vec2<f32>)->vec4<f32>{
 let s=slots[b.slots.x+k];
 let t=clamp((p-s.region.xy)/s.region.zw-vec2(.5),vec2(0.),s.atlas.zw-vec2(1.));
 return textureSampleLevel(source,linear,(s.atlas.xy+t+.5)/vec2<f32>(textureDimensions(source)),0.);
}
// The blur at `p`, and how much of it replaces the backdrop: between levels
// an octave apart, blended by where sigma falls; below the last level, that
// level faded into the backdrop.
struct Blend { color:vec4<f32>, weight:f32 }
fn blurred(b:Blur, p:vec2<f32>)->Blend{
 let n=b.slots.y;
 if n==1u{return Blend(level(b,0u,p),1.);}
 let s=sigma(b,p);
 if s<=b.effect.w{return Blend(level(b,n-1u,p),s/b.effect.w);}
 let octave=log2(b.effect.z/s);let k=u32(min(floor(octave),f32(n-2u)));
 return Blend(lerp(level(b,k,p),level(b,k+1u,p),clamp(octave-f32(k),0.,1.)),1.);
}
// Without dual-source blending: the area's pixels as they were, from their slot.
fn composite(b:Blur, p:vec4<f32>)->vec4<f32>{
 let s=slots[b.slots.z];
 let before=textureLoad(original,vec2<i32>(s.atlas.xy)+vec2<i32>(p.xy-s.region.xy),0);
 let blend=blurred(b,p.xy);
 return lerp(before,blend.color,amount(b,p.xy)*blend.weight);
}
@fragment fn fs(v:Vertex)->@location(0) vec4<f32>{return composite(blurs[v.index],v.p);}
// Drawn at presentation: the retained target and the drawable.
struct Both { @location(0) retained:vec4<f32>, @location(1) drawable:vec4<f32> }
@fragment fn fs_both(v:Vertex)->Both{
 let color=composite(blurs[v.index],v.p);return Both(color,color);
}
