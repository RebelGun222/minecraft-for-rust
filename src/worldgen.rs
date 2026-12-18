//! Seed and positional randomness for the pinned 26.4.1 Overworld.
//! This is an independently verified foundation, not a terrain generator.

const JAVA_DECIMAL_ZERO:[u16;37]=[
    0x30,0x660,0x6f0,0x7c0,0x966,0x9e6,0xa66,0xae6,0xb66,0xbe6,0xc66,0xce6,
    0xd66,0xde6,0xe50,0xed0,0xf20,0x1040,0x1090,0x17e0,0x1810,0x1946,0x19d0,0x1a80,
    0x1a90,0x1b50,0x1bb0,0x1c40,0x1c50,0xa620,0xa8d0,0xa900,0xa9d0,0xa9f0,0xaa50,0xabf0,0xff10,
];
pub fn parse_seed(text:&str)->Option<i64>{
    let s=text.trim_matches(|c:char|c<='\u{20}');
    if s.is_empty(){return None}
    let units=s.encode_utf16().collect::<Vec<_>>();
    let (neg,digits)=match units.as_slice(){
        [45,rest @ ..]=>(true,rest),
        [43,rest @ ..]=>(false,rest),
        rest=>(false,rest),
    };
    let value=digits.iter().try_fold(0i64,|acc,&c|{
        let at=JAVA_DECIMAL_ZERO.partition_point(|&z|z<=c);
        let digit=c.checked_sub(*JAVA_DECIMAL_ZERO.get(at.checked_sub(1)?)?)?;
        if digit>9{return None}
        acc.checked_mul(10)?.checked_sub(i64::from(digit))
    });
    if !digits.is_empty()
        && let Some(n)=value.and_then(|n|if neg{Some(n)}else{n.checked_neg()}){
        return Some(n)
    }
    let h=units.into_iter().fold(0_i32,|h,c|h.wrapping_mul(31).wrapping_add(i32::from(c)));
    Some(i64::from(h))
}
const GOLD:u64=0x9e3779b97f4a7c15;
const SILVER:u64=0x6a09e667f3bcc909;

fn mix_stafford13(mut v:u64)->u64{
    v=(v^(v>>30)).wrapping_mul(0xbf58476d1ce4e5b9);
    v=(v^(v>>27)).wrapping_mul(0x94d049bb133111eb);
    v^(v>>31)
}

pub struct WorldRandom {lo:u64, hi:u64}
pub struct PositionalRandom {lo:u64, hi:u64}
impl WorldRandom{
    pub fn new(seed:i64)->Self{
        let lo=seed as u64^SILVER;
        Self::from_words(mix_stafford13(lo),mix_stafford13(lo.wrapping_add(GOLD)))
    }
    fn from_words(lo:u64,hi:u64)->Self{if lo==0&&hi==0{Self{lo:GOLD,hi:SILVER}}else{Self{lo,hi}}}
    pub fn word(&mut self)->u64{
        let result=self.lo.wrapping_add(self.hi).rotate_left(17).wrapping_add(self.lo);
        let mixed=self.hi^self.lo;
        self.lo=self.lo.rotate_left(49)^mixed^(mixed<<21);
        self.hi=mixed.rotate_left(28);
        result
    }
    pub fn bounded(&mut self,bound:u32)->u32{
        assert!((1..=i32::MAX as u32).contains(&bound));
        let threshold=bound.wrapping_neg()%bound;
        loop {
            let product=u64::from(self.word() as u32)*u64::from(bound);
            if product as u32>=threshold{return (product>>32) as u32}
        }
    }
    pub fn positional(&mut self)->PositionalRandom{
        PositionalRandom{lo:self.word(),hi:self.word()}
    }
}
impl PositionalRandom{
    pub fn named(&self,key:&str)->WorldRandom{
        let h=md5::compute(key.as_bytes()).0;
        let lo=u64::from_be_bytes(h[..8].try_into().unwrap());
        let hi=u64::from_be_bytes(h[8..].try_into().unwrap());
        WorldRandom::from_words(lo^self.lo,hi^self.hi)
    }
    pub fn at(&self,p:[i32;3])->WorldRandom{
        let seed=crate::minecraft::position_random::seed_for_block(p) as u64;
        WorldRandom::from_words(seed^self.lo,self.hi)
    }
}

#[test]
#[ignore="uses the pinned Java 26.4.1 worldgen oracle"]
fn vanilla_seed_parsing_and_random_streams(){
    let root=std::path::PathBuf::from(std::env::var_os("MC_WORLDGEN_FIXTURE").unwrap());
    let seed_rows=std::fs::read_to_string(root.join("seeds.tsv")).unwrap();
    assert_eq!(seed_rows.lines().count(),60);
    for row in seed_rows.lines(){
        let (hex,want)=row.split_once('\t').unwrap();
        let raw=(0..hex.len()).step_by(2).map(|i|u8::from_str_radix(&hex[i..i+2],16).unwrap()).collect::<Vec<_>>();
        let source=String::from_utf8(raw).unwrap();
        assert_eq!(parse_seed(&source),want.parse::<i64>().ok(),"{source:?}");
    }
    let random_rows=std::fs::read_to_string(root.join("random.txt")).unwrap();
    assert_eq!(random_rows.lines().count(),987);
    let mut rng=WorldRandom::new(0);
    let mut group=None;
    for row in random_rows.lines(){
        let t=row.split_ascii_whitespace().collect::<Vec<_>>();
        let n=t[1].parse::<i64>().unwrap();
        if group!=Some((t[0],n)){
            group=Some((t[0],n));rng=WorldRandom::new(n);
        }
        let got=match t[0]{
            "long"=>rng.word() as i64,
            "bound"=>i64::from(rng.bounded(t[2].parse().unwrap())),
            "hash"=>WorldRandom::new(n).positional().named(t[2]).word() as i64,
            "pos"=>WorldRandom::new(n).positional().at([t[2].parse().unwrap(),64,t[3].parse().unwrap()]).word() as i64,
            _=>panic!("bad fixture {row}"),
        };
        assert_eq!(got,t.last().unwrap().parse::<i64>().unwrap(),"{row}");
    }
}

#[test]
#[ignore="uses the pinned Java 26.4.1 gradient-noise oracle"]
fn vanilla_perlin_gradient_sample_bits(){
    let root=std::path::PathBuf::from(std::env::var_os("MC_WORLDGEN_FIXTURE").unwrap());
    let rows=std::fs::read_to_string(root.join("perlin.txt")).unwrap();
    assert_eq!(rows.lines().count(),896);
    let mut last=None;
    let mut noise=PerlinNoise::new(&mut WorldRandom::new(0));
    for row in rows.lines(){
        let t=row.split_ascii_whitespace().collect::<Vec<_>>();
        let seed=t[0].parse::<i64>().unwrap();
        if last!=Some(seed){noise=PerlinNoise::new(&mut WorldRandom::new(seed));last=Some(seed);}
        let p=std::array::from_fn(|i|t[i+1].parse::<f64>().unwrap());
        assert_eq!(noise.sample(p).to_bits(),u32::from_str_radix(t[4],16).unwrap(),"{row}");
    }
}
pub struct PerlinNoise {
    offset:[f64;3],
    permutation:[u8;256],
}
const GRADIENTS:[[f32;3];16]=[
    [1.,1.,0.],[-1.,1.,0.],[1.,-1.,0.],[-1.,-1.,0.],
    [1.,0.,1.],[-1.,0.,1.],[1.,0.,-1.],[-1.,0.,-1.],
    [0.,1.,1.],[0.,-1.,1.],[0.,1.,-1.],[0.,-1.,-1.],
    [1.,1.,0.],[0.,-1.,1.],[-1.,1.,0.],[0.,-1.,-1.],
];

fn wrapped_coordinate(x:f64)->f64{
    let half=(16_777_216_f64).next_down();
    if x>=-half&&x<half {x} else {
        const PERIOD:f64=33_554_432.;
        x-((x/PERIOD+0.5).floor()*PERIOD)
    }
}
impl PerlinNoise{
    pub fn new(rng:&mut WorldRandom)->Self{
        let offset=std::array::from_fn(|_|((rng.word()>>11) as f64)*(256./9_007_199_254_740_992.));
        let mut permutation=std::array::from_fn(|i|i as u8);
        for i in 0..256{permutation.swap(i,i+rng.bounded((256-i) as u32) as usize);}
        Self{offset,permutation}
    }
    pub fn sample(&self,p:[f64;3])->f32{
        let q:[f64;3]=std::array::from_fn(|axis|wrapped_coordinate(p[axis])+self.offset[axis]);
        let [ix,iy,iz]=q.map(|v|v.floor() as i32);
        let [x,y,z]=[ (q[0]-f64::from(ix)) as f32,(q[1]-f64::from(iy)) as f32,(q[2]-f64::from(iz)) as f32 ];
        let perm=|n:i32|i32::from(self.permutation[(n&255) as usize]);
        let corner=|ox:i32,oy:i32,oz:i32|{
            let h=perm(perm(perm(ix+ox)+iy+oy)+iz+oz) & 15;
            let [a,b,c]=GRADIENTS[h as usize];
            a*(x-ox as f32)+b*(y-oy as f32)+c*(z-oz as f32)
        };
        let fade=|t:f32|t*t*t*(t*(t*6.-15.)+10.);
        let lerp=|t:f32,a:f32,b:f32|a+t*(b-a);
        let fx=fade(x);
        let fy=fade(y);
        let layer=|dz|lerp(fy,lerp(fx,corner(0,0,dz),corner(1,0,dz)),lerp(fx,corner(0,1,dz),corner(1,1,dz)));
        lerp(fade(z),layer(0),layer(1))
    }
}
