#!/usr/bin/env python3
# Windows-ikon: godkänd källbild norr_win_icon_v3.jpg (sha 6514604a...) -> 36x36 RGBA.
# Färgnyckel mot rutans bakgrund (28,28,30): alfa från avvikelse med mjuk tröskel, avpremultiplicering, beskärning till W+in,
# premultiplicerad Lanczos-nedskalning (ingen halo).
import hashlib, numpy as np
from PIL import Image
SRC='norr_win_icon_v3.jpg'
assert hashlib.sha256(open(SRC,'rb').read()).hexdigest()=='6514604ac4461edcd3d61529291254c9dfade7b7e5cecb0cafbaba122895abf3'
a=np.array(Image.open(SRC).convert('RGB')).astype(np.float64)
BG=np.array([28.,28.,30.])
H,W,_=a.shape
# bara insidan av den rundade rutan (marginal mot rutkanten)
inside=np.zeros((H,W),bool); inside[60:H-60,60:W-60]=True
import scipy.ndimage as ndi
_dev=np.abs(a-BG).max(axis=2)*inside
_lab,_n=ndi.label(ndi.binary_dilation(_dev>6,iterations=6))
_edge=set(np.unique(np.r_[_lab[60,:],_lab[H-61,:],_lab[:,60],_lab[:,W-61]]))-{0}
inside&=~np.isin(_lab,list(_edge))
dev=np.abs(a-BG).max(axis=2)
T0,T1=14.,70.   # under T0 = bakgrund/JPEG-brus, över T1 = helt opakt
al=np.clip((dev-T0)/(T1-T0),0,1)*inside
# färg: avpremultiplicera mot BG
with np.errstate(invalid='ignore',divide='ignore'):
    col=np.where(al[...,None]>0,(a-BG*(1-al[...,None]))/np.maximum(al[...,None],1e-6),0)
col=np.clip(col,0,255)
ys,xs=np.nonzero(al>0.02); y0,y1,x0,x1=ys.min(),ys.max()+1,xs.min(),xs.max()+1
print('bbox',x0,y0,x1,y1)
side=max(x1-x0,y1-y0); pad=int(side*0.02); side+=2*pad
cx,cy=(x0+x1)//2,(y0+y1)//2
X0,Y0=cx-side//2,cy-side//2
def crop(arr):
    out=np.zeros((side,side)+arr.shape[2:]); 
    sx0,sy0=max(X0,0),max(Y0,0); sx1,sy1=min(X0+side,W),min(Y0+side,H)
    out[sy0-Y0:sy1-Y0, sx0-X0:sx1-X0]=arr[sy0:sy1,sx0:sx1]; return out
c=crop(col); m=crop(al)
# linjeförstärkning för 36 px: grå dilatation av vita konturer (ca 0,35 px i målstorlek)
DIL=int(__import__('os').environ.get('WIN_DIL','11'))
if DIL>1:
    import scipy.ndimage as ndi
    white=(c.min(axis=2)>150).astype(float)*m
    wd=ndi.grey_dilation(white,size=(DIL,DIL))
    add=np.clip(wd-m,0,1)
    c=np.where(add[...,None]>0,(c*m[...,None]+np.array([242.,244.,244.])*add[...,None])/np.maximum(m+add,1e-6)[...,None],c)
    m=np.clip(m+add,0,1)
pm=(c*m[...,None])  # premultiplicerad
def rs(ch,n): return np.array(Image.fromarray(ch.astype(np.float32),'F').resize((n,n),Image.LANCZOS))
def build(n):
    A=np.clip(rs(m,n),0,1); P=np.stack([rs(pm[...,i],n) for i in range(3)],-1)
    C=np.where(A[...,None]>1e-3,P/np.maximum(A[...,None],1e-3),0)
    A[A<0.03]=0
    return Image.fromarray(np.dstack([np.clip(C,0,255),A*255]).round().astype('uint8'),'RGBA')
build(36).save('winicon_v3_36.png')
build(512).save('winicon_v3_512.png')
print('V3_OK')
