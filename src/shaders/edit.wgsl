// 샘플 편집 작업 전용. CPU와 같은 방식으로 좌우 채널의 시간축을 공유한다.
@group(0) @binding(0) var<storage, read> pcm: array<f32>;
@group(0) @binding(1) var<storage, read> params: array<u32>;
@group(0) @binding(2) var<storage, read_write> result: array<f32>;

@compute @workgroup_size(128)
fn resample(@builtin(global_invocation_id) gid: vec3u) {
    let i = gid.x;
    let ch = params[0];
    if (i >= arrayLength(&result) / ch) {return;}
    let cutoff = bitcast<f32>(params[1]);
    let center = params[2 + 2*i];
    let frac = bitcast<f32>(params[3 + 2*i]);
    var sum = vec2f(0.);
    var total = 0.;
    for(var j = max(15u, center)-15u; j < min(center+17u, arrayLength(&pcm)/ch); j++){
        let a = 3.14159265359 * (f32(i32(center)-i32(j)) + frac);
        var w = cutoff;
        if (abs(a)>0.000001) {w=sin(a*cutoff)/a;}
        w *= 0.5 + 0.5*cos(a/16.);
        total += w;
        sum.x += pcm[j*ch]*w;
        if (ch==2) {sum.y += pcm[j*ch+1]*w;}
    }
    result[i*ch]=sum.x/total;
    if(ch==2){result[i*ch+1]=sum.y/total;}
}

@compute @workgroup_size(128)
fn loops(@builtin(global_invocation_id) gid: vec3u) {
    let i = gid.x;
    if (i>=arrayLength(&result)){return;}
    let ch=params[0];
    let win=params[1];
    let a=params[2]+(i/params[6])*params[3];
    let b=params[4]+(i%params[6])*params[5];
    var diff=0.;
    var energy=0.;
    var left=0.;
    for(var j=0u;j<win*2;j+=max(1u,win/24)){
        for(var c=0u;c<ch;c++){
            let x=pcm[(a+j-win)*ch+c];
            let y=pcm[(b+j-win)*ch+c];
            diff+=(x-y)*(x-y);
            energy+=x*x+y*y;
            left+=x*x;
        }
    }
    result[i]=select(diff/max(energy,1e-20),1.,left<1e-6);
}

// 직전 조각 뒷부분과 다음 조각의 후보를 병렬 비교한다. 겹치는 부분의 합성은 CPU에서 한다.
var<workgroup> scores:array<f32,128>;
var<workgroup> offsets:array<u32,128>;
var<workgroup> previous:u32;
@compute @workgroup_size(128)
fn alignment(@builtin(local_invocation_index) id:u32) {
    let ch=params[0];
    let hop=params[1];
    let n=arrayLength(&pcm)/ch;
    for(var i=0u;i<arrayLength(&result);i++){
        let ref_pos=workgroupUniformLoad(&previous)+hop;
        let center=params[i+2];
        var score=-1.e30;
        var best=center;
        let end=min(n-2*hop,center+hop/2);
        for(var k=max(center,hop/2)-hop/2+id;k<=end;k+=128){
            var diff=0.;
            var energy=1.e-10;
            for(var j=0u;j<hop;j+=max(1u,hop/48)){
                for(var c=0u;c<ch;c++){
                    let a=pcm[(ref_pos+j)*ch+c];
                    let b=pcm[(k+j)*ch+c];
                    diff+=(a-b)*(a-b);
                    energy+=a*a+b*b;
                }
            }
            let v=-diff/energy-0.015*f32(abs(i32(k)-i32(center)))/f32(hop);
            if(v>score){score=v;best=k;}
        }
        scores[id]=score;
        offsets[id]=best;
        workgroupBarrier();
        for(var half_size=64u;half_size>0;half_size/=2){
            if(id<half_size){
                let other=id+half_size;
                if(scores[other]>scores[id] || (scores[other]==scores[id] && offsets[other]<offsets[id])){
                    scores[id]=scores[other];
                    offsets[id]=offsets[other];
                }
            }
            workgroupBarrier();
        }
        if(id==0){
            previous=offsets[0];
            result[i]=f32(previous);
        }
    }
}

// 기준음 후보 한 개당 한 그룹. 각 그룹 내에서 분자와 분모를 함께 합산한다.
var<workgroup> partial:array<vec3f,128>;
@compute @workgroup_size(128)
fn correlation(@builtin(workgroup_id) group:vec3u, @builtin(local_invocation_index) id:u32) {
    let lag=group.x;
    var accum=vec3f(0.);
    for(var j=id;j+lag<params[0];j+=128){
        let a=pcm[j];
        let b=pcm[j+lag];
        accum+=vec3f(a*a,b*b,a*b);
    }
    partial[id]=accum;
    workgroupBarrier();
    for(var step=64u;step>0;step/=2){
        if(id<step){partial[id]+=partial[id+step];}
        workgroupBarrier();
    }
    if(id==0){
        let v=partial[0];
        result[lag]=v.z/max(sqrt(v.x*v.y),1e-12);
    }
}

// PCM 정수화. 24비트까지는 정수 결과를 f32로 정확히 표현할 수 있다.
// 0.5를 더하는 방법은 경계 바로 아래를 반올림할 수 있어 소수부를 직접 비교한다.
@compute @workgroup_size(128)
fn quantize(@builtin(global_invocation_id) gid: vec3u) {
    let i = gid.x;
    if (i >= arrayLength(&pcm)) {return;}
    let scale = f32(params[0]);
    let x = clamp(pcm[i], -1., 1.) * scale;
    let whole = trunc(x);
    result[i] = min(scale-1., whole + select(0., sign(x), abs(x-whole) >= 0.5));
}
