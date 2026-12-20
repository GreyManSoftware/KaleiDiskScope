// All geometry and hit targets share the same projection in scene.rs.
struct Varying {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
    @location(1) color: vec3f,
    @location(2) params: vec4f,
};
@vertex fn vs(@location(0) p: vec2f, @location(1) uv: vec2f,
              @location(2) color: vec3f, @location(3) params: vec4f) -> Varying {
    return Varying(vec4f(p,0,1),uv,color,params);
}
fn line(t:f32,w:f32) -> f32 {return 1.-smoothstep(0.,w,abs(t));}
fn pulse(t:f32,w:f32) -> f32 {return line(fract(t+0.5)-0.5,w);}
fn hash(p:vec2f) -> f32 {
    let q = fract(p*vec2f(0.1031,0.0973));
    return fract((q.x+q.y)*31.34*(q.x+4.13));
}
@fragment fn fs(v:Varying) -> @location(0) vec4f {
    let u=v.uv.x; let t=v.uv.y;
    let kind=i32(v.params.x+0.5); let light=v.params.y;
    let a=v.params.z+u*v.params.w;
    let base=v.color;
    let grain=hash(floor(v.pos.xy))-0.5;
    let edge=min(v.uv,vec2f(1.)-v.uv)/max(fwidth(v.uv),vec2f(.000001));
    let rim=line(min(edge.x,edge.y),2.);
    var rgb=base;
    switch kind {
      case 0: {
        let r=length(v.uv);
        let ang=atan2(t,u)/6.283185;
        rgb=vec3f(.035,.06,.102)+vec3f(.052,.112,.15)*exp(-1.37*r*r);
        let grid=(pulse((u+t)*6.,.016)+pulse((u-t)*6.,.016))*.042;
        if(light==1.){
            rgb+=vec3f(grid+.015)+vec3f(.0,.018,.01);
        }else{
            let orbit=pulse(r*6.,.014)*.056+pulse(ang*24.,.009)*.047;
            let ticks=pulse(ang*200.,.15)*line(r-1.101,.018)+pulse(ang*40.,.034)*line(r-1.11,.043);
            rgb+=vec3f(.61,.83,1.)*(orbit+line(r-1.061,.004)*.29+ticks*.45+line(r-1.176,.0025)*.15);
        }
        rgb+=grain*.013;
      }
      case 1: {
        let n=max(1.,round(v.params.w*10.));
        let x=fract(u*n);
        let k=hash(vec2f(floor(u*n),v.params.z));
        let y=.31+.43*k;
        let dx=min(x,1.-x);
        let cut=select(0.,1.,dx<.5*min(t/y,(1.-t)/(1.-y)));
        let glint=pow(abs(cos(a+.82)),12.);
        let f=.52+.42*t+.15*k+cut*select(-.17,.08,x>.5);
        rgb=base*f+vec3f(.13,.16,.19)*(smoothstep(.55,.58,t)*.28+glint);
        rgb=mix(rgb,vec3f(.91,1.,1.),.23*line(t-.89,.135)+.16*line(dx,.013)+.14*line(t-.05,.03));
        rgb+=pulse(t*65.,.13)*smoothstep(.82,.9,t)*.09;
        rgb+=light*vec3f(.14,.17,.15);
        rgb=mix(rgb,vec3f(.91,1.,1.),rim*(.36+light*.64));
        rgb*=1.-line(edge.x,1.)*.38*(1.-light);
      }
      case 2: {
        rgb=base*(.2+.3*t+.19*pow(abs(cos(a+.6)),12.))+.055*vec3f(1.);
        rgb+=vec3f(.09)*pulse(t*4.,.15);
      }
      case 3: {
        let sheen=pow(abs(cos(a+.65)),9.)+.34*pow(abs(sin(a*2.)),16.);
        rgb=base*(.55+.31*t)+vec3f(.23,.25,.27)*sheen;
        rgb+=pulse(t*38.,.32)*.109+grain*.018+line(t-.96,.017)*.16;
        rgb=mix(rgb,vec3f(.87,.96,1.),rim*.53+light*.27);
        rgb*=1.-line(edge.x,1.7)*.54*(1.-light);
      }
      case 4: {
        let r=length(v.uv);
        if(r>1.){discard;}
        rgb=vec3f(.035,.071,.111)+vec3f(.14,.18,.19)*(.12+.85*line(r-.948,.06))*(1.-t*.6);
        rgb+=.33*line(r-.88,.013)+.3*line(r-.988,.012);
        rgb+=.31*pulse(atan2(t,u)*12.7324,.13)*line(r-.82,.045);
      }
      case 5: {
        rgb=base*(.81-.3*t)+.13*vec3f(1.)*pulse(t*v.params.z,.095);
        rgb+=vec3f(.05)*rim+light*.11;
        rgb=mix(rgb,vec3f(1.),light*rim*.73);
      }
      case 6: {
        rgb=mix(base,vec3f(.98,1.,1.),.26+.26*(1.-u)*t+light*.25);
        rgb+=rim*.17;
      }
      default: {rgb=base;}
    }
    return vec4f(clamp(rgb,vec3f(0.),vec3f(1.)),1.);
}
