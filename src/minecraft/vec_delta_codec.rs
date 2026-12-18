// net.minecraft.network.protocol.game.VecDeltaCodec
#[derive(Default)]
pub struct VecDeltaCodec {pub base:[f64;3]}
impl VecDeltaCodec {
    pub fn encode(v:f64)->i64 {
        // Java Math.round ties toward +infinity, including negative values.
        let scaled=v*4096.;
        let floor=scaled.floor();
        (if scaled-floor>=0.5 {floor+1.}else{floor}) as i64
    }
    pub fn decode(n:i64)->f64{n as f64/4096.}
    pub fn decode_xyz(&self,d:[i64;3])->[f64;3]{
        std::array::from_fn(|i|if d[i]==0 {self.base[i]}else{Self::decode(Self::encode(self.base[i]).wrapping_add(d[i]))})
    }
    #[cfg(test)]
    pub fn encoding_precision_loss(v:f64)->f64{Self::decode(Self::encode(v))-v}
    #[cfg(test)]
    pub fn is_delta_too_big(d:[i64;3])->bool{d.iter().any(|&v|i16::try_from(v).is_err())}
    #[cfg(test)]
    pub fn try_encode(&self,p:[f64;3])->Option<[i16;3]>{
        let d=std::array::from_fn(|i|Self::encode(p[i]).wrapping_sub(Self::encode(self.base[i])));
        (!Self::is_delta_too_big(d)).then(||d.map(|n|n as i16))
    }
}
#[test]
fn rounding_and_unchanged_axes(){
    let c=VecDeltaCodec{base:[-0.5/4096.,0.123456,0.]};
    assert_eq!(c.decode_xyz([1,0,0]),[1./4096.,0.123456,0.]);
    assert!(c.try_encode([8.,0.,0.]).is_none());
    assert_eq!(c.try_encode([-8.,0.123456,0.]),Some([-32768,0,0]));
}
