#!/usr/bin/env python3
"""Independent release gate over exact APK/Core bytes, binary AXML/DEX/ELF,
verified repository tree and existing independently rebuilt native artifacts.
Never builds, signs, installs, uploads or reads private signing material."""
import argparse,hashlib,io,json,os,re,stat,struct,subprocess,sys,xml.etree.ElementTree as ET,zipfile,zlib
from pathlib import Path,PurePosixPath
R=Path(__file__).resolve().parent
PREF='native-evaluation/'
APP='io.opencore.voxelpreview'
ANDROID='http://schemas.android.com/apk/res/android'
NATIVE='lib/arm64-v8a/libvoxelpreview.so'
TYPED='lib/arm64-v8a/libtyped_core.so'
OLD_APK='b941da81abbf2a923bc4cfc5ca1b6ac66a19d691d393272032eb706c0befd8b7'
OLD_CORE='1623c513da85d51e8b0465f7789a701df777a61df8a8fe710660c3f5049e754e'
OLD_NATIVE='fdf8e4ea24e53686f26aa1eccbb7289096c1f0f36a3e1e0806c58ba60c98d81a'
OLD_TYPED='69b7ef51aed687e831d659a8806184628df84f5d398d0342a026c655d9dce14a'
SIGNER='d7675c29f28d59e09f9185dcc945882fb328ae78d8f37bca4d4186fcf992a2e6'
PUBKEY='749493760be99398c90ac82ff500566bec755fe1d352c274c018a45fe3f653bc'
NEW_NATIVE='f3a1284309e0b518e1166eb46c4c587d1c61d7557ab38ea5c2955a238553a4b7'
NEW_APK='bdd749b60a370779b8b20679f026faa13077623b3ef7d0ce59e09ce4208deb91'
NEW_CORE='77e755a5b161b298634e578b18f3554144f421bbedc57f5c65cc16bcd52c5d04'
EXTRA_PIN='240b86ba915dae6817fa666b03d02568bffe8e38b69ef162beade403a0255152'
EXPORT_PIN='ffcb4d780a29a2059c3206ae62db2a375d2a8f3a4939edeaff8d8c40a42df1d6'
APK_SET={'AndroidManifest.xml','resources.arsc','classes.dex',NATIVE,'assets/license/LICENSE-OpenCore-Apache-2.0',
         'assets/license/Rust-LICENSE-APACHE','assets/license/Rust-LICENSE-MIT','assets/license/Rust-COPYRIGHT-library.html'}
CORE_META={'README.txt','manifest.json',NATIVE,TYPED,'include/typed_core.h','licenses/Rust-LICENSE-APACHE',
           'licenses/Rust-LICENSE-MIT','licenses/Rust-COPYRIGHT-library.html'}
NEEDED={'libGLESv3.so','libEGL.so','liblog.so','libdl.so','libm.so','libc.so'}
OLD_ACT=['.LauncherActivity','.MainActivity','.TypedSectionViewerActivity','.StreamingPreviewActivity','.StreamingBenchmarkActivity','.EditableStreamingActivity']
NEW_ACT='.OriginalScene3DManualActivity'
NEW_METHODS={
 'nativeSceneOpen':'(IIIIFFFI)J','nativeSceneRendererCreate':'(JJII)I','nativeSceneControl':'(JJJIFFFFF)I',
 'nativeSceneBeginShift':'(JJJIII)J','nativeSceneBeginTeleport':'(JJJIIIFFF)J','nativeSceneStage':'(JJJ)I',
 'nativeSceneCommit':'(JJJ)I','nativeSceneCancel':'(JJJ)I','nativeSceneTeleportCurrent':'(JJJFFF)I',
 'nativeSceneDraw':'(JJJ)I','nativeSceneReset':'(JJ)I','nativeSceneRelease':'(JJ)I','nativeSceneContextLost':'(JJ)I',
 'nativeSceneClose':'(JJ)I','nativeSceneInfo':'(J)[J','nativeSceneCopyTargetCreate':'(JJIIJ)J',
 'nativeSceneCopyCurrent':'(JJJJJ)I','nativeSceneCopyTargetClose':'(JJJ)I','nativeSceneDefaultAcquire':'(JJII)J',
 'nativeScenePresentDefault':'(JJJJJJ)I','nativeSceneDefaultRetire':'(JJJ)I','nativeScenePresentInfo':'(J)[J',
}
def req(v,m):
 if not v:raise ValueError(m)
def sha(data):return hashlib.sha256(data).hexdigest()
def strict_obj(pairs):
 x={}
 for k,v in pairs:req(k not in x,'duplicate JSON key');x[k]=v
 return x
def loads(data):
 return json.loads(data,object_pairs_hook=strict_obj,parse_constant=lambda _:(_ for _ in ()).throw(ValueError('nonfinite JSON')))
def read(path,cap):
 p=Path(path);s=p.stat()
 req(stat.S_ISREG(s.st_mode)and 0<s.st_size<=cap,'bounded regular input')
 b=p.read_bytes();req(len(b)==s.st_size,'input changed');return b
def reach(b,off,n):
 req(type(off)is int and type(n)is int and 0<=off<=len(b) and 0<=n<=len(b)-off,'binary extent');return off
def unpack(b,format,o):
 return struct.unpack_from(format,b,reach(b,o,struct.calcsize(format)))
def u16(b,o):return unpack(b,'<H',o)[0]
def u32(b,o):return unpack(b,'<I',o)[0]
def cmd(*a):
 return subprocess.check_output([str(x)for x in a],timeout=30,stderr=subprocess.STDOUT)
def git(repo,*a):return cmd('git','-C',repo,*a)
def zipcheck(path,cap,expected_size=None):
 raw=read(path,cap)
 if expected_size is not None:req(len(raw)==expected_size,'archive size')
 z=zipfile.ZipFile(io.BytesIO(raw));infos=z.infolist()
 req(not z.comment,'canonical archive comment')
 req(0<len(infos)<=512 and len(infos)==len(set(i.filename for i in infos)),'archive count/duplicate')
 req(sum(i.file_size for i in infos)<=32*1024*1024,'archive expansion cap')
 for i in infos:
  f=i.filename
  req(f and not f.startswith('/')and '\\'not in f and all(p not in ('','.','..')for p in f.split('/')),'archive path')
  req(not i.is_dir()and i.flag_bits==0 and i.compress_type in (zipfile.ZIP_STORED,zipfile.ZIP_DEFLATED),'archive file/flags/compression')
  req(i.create_system!=3 or stat.S_ISREG(i.external_attr>>16),'archive regular Unix entry')
  off=i.header_offset;reach(raw,off,30);h=unpack(raw,'<4s5H3I2H',off)
  req(h[0]==b'PK\x03\x04'and h[2]==i.flag_bits and h[3]==i.compress_type and h[6]==i.CRC and h[7]==i.compress_size and h[8]==i.file_size,'local header flags/method/CRC/length')
  name_end=off+30+h[-2];data_off=reach(raw,name_end,h[-1])+h[-1]
  req(raw[off+30:name_end]==f.encode('utf-8'),'local ZIP name')
  reach(raw,data_off,i.compress_size)
 req(z.testzip()is None,'archive CRC')
 return raw,z
def cstr(b,o):
 reach(b,o,1);end=b.find(b'\0',o);req(end>=o,'unterminated symbol string')
 return b[o:end].decode('ascii')
def elf(b):
 hdr=unpack(b,'<16sHHIQQQIHHHHHH',0)
 ident,typ,machine,vers,entry,phoff,shoff,flags,ehsize,phentsize,phnum,shentsize,shnum,shstr=hdr
 req(ident[:7]==b'\x7fELF\x02\x01\x01'and typ==3 and machine==183 and vers==1 and ehsize==64,'ELF64 little AArch64 DSO')
 req(phentsize==56 and 1<=phnum<=64 and shentsize==64 and 1<=shnum<=1024 and shstr<shnum,'ELF header dimensions')
 reach(b,phoff,phnum*phentsize);reach(b,shoff,shnum*shentsize)
 loads=[];stack=[]
 for i in range(phnum):
  ptype,pflags,off,va,pa,fs,ms,align=unpack(b,'<IIQQQQQQ',phoff+i*56)
  if fs:reach(b,off,fs)
  if ptype==1:
   req(fs<=ms and align==16384 and off%16384==va%16384 and pflags&3!=3,'PT_LOAD 16KiB/WX')
   loads.append((off,va,fs,ms,pflags))
  if ptype==0x6474e551:stack.append(pflags)
 req(len(loads)==4 and len(stack)==1 and not(stack[0]&1),'exact4 PT_LOAD and nonexec GNU_STACK')
 secs=[]
 for i in range(shnum):
  s=unpack(b,'<IIQQQQIIQQ',shoff+i*64);_,st,_,_,off,n,link,info,align,ent=s
  req(link<shnum,'ELF bad section link')
  if st!=8 and n:reach(b,off,n)
  secs.append(s)
 def secdata(i):
  s=secs[i];return b[s[4]:s[4]+s[5]]
 req(secs[shstr][1]==3,'ELF shstr type');names=[cstr(secdata(shstr),s[0])for s in secs]
 ds=[i for i,s in enumerate(secs)if s[1]==11];dy=[i for i,s in enumerate(secs)if s[1]==6]
 req(len(ds)==1 and len(dy)==1 and names[ds[0]]=='.dynsym'and names[dy[0]]=='.dynamic','ELF dynamic sections')
 i=ds[0];s=secs[i];req(s[9]==24 and s[5]%24==0 and secs[s[6]][1]==3,'ELF dynsym extent/link')
 namestr=secdata(s[6]);exports=set();imports=set()
 for off in range(s[4],s[4]+s[5],24):
  nm,info,other,ndx,val,size=unpack(b,'<IBBHQQ',off);bind,typ=info>>4,info&15
  if bind not in (1,2,10):continue
  name=cstr(namestr,nm);req(name,'empty dynamic external symbol')
  if ndx==0:imports.add(name);continue
  req(bind==1 and typ==2 and other&3==0 and ndx<shnum and name not in exports,'exact exported GLOBAL DEFAULT FUNC')
  exports.add(name)
 i=dy[0];s=secs[i];req(s[9]==16 and s[5]%16==0 and secs[s[6]][1]==3,'ELF dynamic extent/link')
 namestr=secdata(s[6]);needed=[];terminated=False
 for off in range(s[4],s[4]+s[5],16):
  tag,val=unpack(b,'<qQ',off)
  if tag==0:terminated=True;continue
  req(not terminated,'dynamic after DT_NULL')
  req(tag not in (15,22,29) and not(tag==30 and val&4),'no RPATH/RUNPATH/TEXTREL')
  if tag==1:needed.append(cstr(namestr,val))
 req(terminated and len(needed)==len(set(needed)),'ELF dependencies')
 return {'exports':exports,'imports':imports,'needed':set(needed),'loads':len(loads)}

# Independent Android binary XML parser. No AAPT text parser imported.
NONE=0xffffffff
def length8(b,o,limit):
 req(o<limit,'AXML UTF8 len');a=b[o];o+=1
 if a&128:req(o<limit,'AXML UTF8 len continuation');a=((a&127)<<8)|b[o];o+=1
 return a,o
def length16(b,o,limit):
 req(o+2<=limit,'AXML UTF16 len');a=u16(b,o);o+=2
 if a&0x8000:req(o+2<=limit,'AXML UTF16 long len');a=((a&0x7fff)<<16)|u16(b,o);o+=2
 return a,o
def axml_pool(b,pos,hs,size):
 req(hs>=28,'AXML string header')
 count,styles,flags,strings,styleoff=unpack(b,'<5I',pos+8)
 req(0<count<=65536 and styles==0 and styleoff==0 and hs+count*4<=strings<size,'AXML bounded string pool')
 out=[];limit=pos+size
 for i in range(count):
  o=pos+strings+u32(b,pos+hs+i*4);req(pos+strings<=o<limit,'AXML string offset')
  if flags&256:
   chars,o=length8(b,o,limit);n,o=length8(b,o,limit);req(o+n<limit and b[o+n]==0,'AXML UTF8 bounded NUL')
   s=b[o:o+n].decode('utf-8');req(len(s.encode('utf-16le'))//2==chars,'AXML UTF8 unit length')
  else:
   n,o=length16(b,o,limit);req(o+n*2+2<=limit and b[o+2*n:o+2*n+2]==b'\0\0','AXML UTF16 NUL')
   s=b[o:o+2*n].decode('utf-16le')
  out.append(s)
 return out
def axml(b):
 typ,hs,size=unpack(b,'<HHI',0);req(typ==3 and hs==8 and size==len(b),'AXML root extent')
 strings=None;stack=[];root=[];namespaces=[];pos=hs
 def stri(i):
  if i==NONE:return None
  req(strings is not None and i<len(strings),'AXML string index');return strings[i]
 while pos<len(b):
  typ,hs,size=unpack(b,'<HHI',pos)
  req(hs>=8 and size>=hs and size%4==0,'AXML chunk extent');reach(b,pos,size)
  if typ==1:
   req(strings is None and not stack,'AXML string pool order');strings=axml_pool(b,pos,hs,size)
  elif typ==0x0180: req(strings is not None and hs==8 and (size-hs)%4==0,'AXML resource map')
  elif typ in (0x0100,0x0101):
   req(hs==16 and size==24,'AXML namespace node');pre,uri=unpack(b,'<II',pos+hs);pair=(stri(pre),stri(uri))
   if typ==0x0100:namespaces.append(pair)
   else:req(namespaces and namespaces.pop()==pair,'AXML namespace nesting')
  elif typ==0x0102:
   req(hs==16 and size>=36,'AXML start node');ext=pos+hs
   ns,nm,astart,asz,nattrs,idx1,idx2,idx3=unpack(b,'<II6H',ext)
   req(astart>=20 and asz==20 and nattrs<=128 and astart+nattrs*20<=size-hs,'AXML attr extent')
   name=(stri(ns),stri(nm));attrs={}
   for i in range(nattrs):
    a=ext+astart+i*20;a_ns,a_name,raw,valsize,res0,vtype,value=unpack(b,'<IIIHBBI',a)
    key=(stri(a_ns),stri(a_name));req(valsize==8 and res0==0 and key not in attrs,'AXML attr duplicate/type')
    if vtype==3:
     v=stri(value);req(v is not None and (raw==NONE or stri(raw)==v),'AXML raw/typed string mismatch')
    elif vtype==0x12:v=bool(value)
    elif vtype in (0x10,0x11,0x01,0x02):v=value
    else:raise ValueError('unexpected manifest typed attr')
    attrs[key]=v
   obj=(name,attrs,[]);(stack[-1][2]if stack else root).append(obj);stack.append(obj)
  elif typ==0x0103:
   req(hs==16 and size==24 and stack,'AXML end node');ns,nm=unpack(b,'<II',pos+hs)
   req(stack.pop()[0]==(stri(ns),stri(nm)),'AXML node nesting')
  else:raise ValueError('unexpected manifest XML chunk')
  pos+=size
 req(pos==len(b)and not stack and not namespaces and len(root)==1,'AXML complete root')
 return root[0]
def attr(node,name,android=True,default=None):return node[1].get((ANDROID if android else None,name),default)
def node_type(node):req(node[0][0]is None,'unexpected XML node namespace');return node[0][1]
def is_bool(value,wanted):return type(value)is bool and value==wanted
def manifest(b,version,code):
 root=axml(b);req(node_type(root)=='manifest'and attr(root,'package',False)==APP,'manifest package')
 req(type(attr(root,'versionCode'))is int and attr(root,'versionCode')==code and attr(root,'versionName')==version,'exact version')
 req(not any(attr(root,x)is not None for x in ('sharedUserId','sharedUserLabel','sharedUserMaxSdkVersion')),'no shared UID')
 groups={node_type(x):x for x in root[2]}
 req(len(root[2])==3 and set(groups)=={'uses-sdk','uses-feature','application'},'zero manifest permissions/components')
 sdk=groups['uses-sdk'];feature=groups['uses-feature'];app=groups['application']
 req(not sdk[2]and not feature[2]and attr(sdk,'minSdkVersion')==29 and attr(sdk,'targetSdkVersion')==35,'SDK29/35')
 req(attr(feature,'glEsVersion')==0x30000 and is_bool(attr(feature,'required'),True),'GLES3')
 req(attr(app,'name')=='.VoxelApplication'and is_bool(attr(app,'allowBackup'),False)and is_bool(attr(app,'usesCleartextTraffic'),False),'application policy')
 req(is_bool(attr(app,'debuggable',default=False),False)and is_bool(attr(app,'testOnly',default=False),False),'release no debug/test')
 req(is_bool(attr(app,'extractNativeLibs'),True),'native extraction policy')
 expect=set(OLD_ACT)|({NEW_ACT}if code==21 else set());acts={}
 for x in app[2]:
  req(node_type(x)=='activity','only Activity components')
  name=attr(x,'name');req(name in expect and name not in acts,'exact activity identity')
  req(is_bool(attr(x,'exported'),name=='.LauncherActivity'),'sole launcher exported')
  req(attr(x,'permission')is None and attr(x,'process')is None,'no component permission/process override')
  if name=='.LauncherActivity':
   req(len(x[2])==1 and node_type(x[2][0])=='intent-filter','launcher intent')
   f=x[2][0];req(len(f[2])==2 and sorted((node_type(c),attr(c,'name'))for c in f[2])==[('action','android.intent.action.MAIN'),('category','android.intent.category.LAUNCHER')],'launcher only MAIN/LAUNCHER')
   req(all(not c[2] for c in f[2]),'intent children')
  else:req(not x[2],'internal activity no intent filter')
  if name==NEW_ACT:req(attr(x,'launchMode')==1,'new exact singleTop Activity')
  acts[name]=attr(x,'exported')
 req(set(acts)==expect,'complete activity set')
 return acts

# Independent DEX native declarations. Ignore arbitrary text bodies/raw
# app strings; canonical method/class/prototype identities ASCII only.
def uleb(b,o):
 result=0
 for i in range(5):
  reach(b,o,1);v=b[o];o+=1
  req(i<4 or v<=15,'DEX ULEB overflow')
  result|=(v&127)<<(i*7)
  if not v&128:return result,o
 raise ValueError('DEX unterminated ULEB')
def dex(b):
 req(len(b)>=112 and re.fullmatch(rb'dex\n0(?:35|37|38|39|40|41)\x00',b[:8]),'DEX version')
 req(u32(b,8)==zlib.adler32(b[12:])&0xffffffff and b[12:32]==hashlib.sha1(b[32:]).digest(),'DEX checksum/signature')
 req(u32(b,32)==len(b)and u32(b,36)==112 and u32(b,40)==0x12345678,'DEX header')
 sizes={}
 for key,offset,unit in [('strings',56,4),('types',64,4),('protos',72,12),('fields',80,8),('methods',88,8),('classes',96,32)]:
  n,o=unpack(b,'<II',offset);req(n<=1_000_000,'DEX count cap');reach(b,o,n*unit);sizes[key]=(n,o)
 n,o=sizes['strings'];strings=[]
 for i in range(n):
  off=u32(b,o+4*i);_,off=uleb(b,off);end=b.find(b'\0',off,min(len(b),off+256*1024))
  req(end>=off,'DEX string extent');strings.append(b[off:end])
 def string(i):
  req(i<len(strings),'DEX string index');return strings[i].decode('ascii')
 n,o=sizes['types'];types=[u32(b,o+4*i)for i in range(n)]
 def td(i):req(i<len(types),'DEX type index');return string(types[i])
 n,o=sizes['protos'];protos=[unpack(b,'<III',o+12*i)for i in range(n)]
 def proto(i):
  req(i<len(protos),'DEX proto index');_,ret,off=protos[i];params=[]
  if off:
   n=u32(b,off);req(n<=1024,'DEX param count')
   reach(b,off+4,n*2);params=[td(u16(b,off+4+2*i))for i in range(n)]
  return '('+''.join(params)+')'+td(ret)
 n,o=sizes['methods'];methods=[unpack(b,'<HHI',o+8*i)for i in range(n)]
 n,o=sizes['classes'];classes=set();natives={}
 for i in range(n):
  ci,af,sup,interfaces,src,ann,off,static=unpack(b,'<8I',o+32*i);klass=td(ci)
  req(klass.startswith('L')and klass.endswith(';')and klass not in classes,'DEX class identity');classes.add(klass)
  if not off:continue
  counts=[]
  for _ in range(4):count,off=uleb(b,off);counts.append(count)
  req(sum(counts[:2])<=sizes['fields'][0]and sum(counts[2:])<=len(methods),'DEX class member cap')
  for count in counts[:2]:
   field=0
   for j in range(count):
    d,off=uleb(b,off);a,off=uleb(b,off);field+=d
    req(field<sizes['fields'][0]and (j==0 or d>0),'DEX field index')
  for count in counts[2:]:
   mid=0
   for j in range(count):
    d,off=uleb(b,off);af,off=uleb(b,off);code,off=uleb(b,off);mid+=d
    req(mid<len(methods)and (j==0 or d>0),'DEX method index');mc,pi,ni=methods[mid]
    req(mc==ci,'DEX member declaring class')
    if af&0x100:
     name=string(ni);signature=proto(pi)
     req(code==0 and af&8 and re.fullmatch(r'[A-Za-z][A-Za-z0-9]*',name)and re.fullmatch(r'L[A-Za-z0-9/]+;',klass),'exact static native declaration')
     key='Java_'+klass[1:-1].replace('/','_')+'_'+name
     req(key not in natives,'overloaded/duplicate JNI native');natives[key]=signature
 return {'classes':classes,'native':natives}

def old_artifacts(apk_path,core_path):
 ar,a=zipcheck(apk_path,16*1024*1024);cr,c=zipcheck(core_path,32*1024*1024)
 req(sha(ar)==OLD_APK and sha(cr)==OLD_CORE,'previous release pins')
 req(set(a.namelist())==APK_SET,'previous APK exact entries')
 pn=a.read(NATIVE);typed=c.read(TYPED)
 req(sha(pn)==OLD_NATIVE and c.read(NATIVE)==pn and sha(typed)==OLD_TYPED,'previous exact native/typed bytes')
 oldelf=elf(pn);oldtyped=elf(typed);olddex=dex(a.read('classes.dex'));oldman=manifest(a.read('AndroidManifest.xml'),'0.20.0',20)
 req(len(oldelf['exports'])==52 and set(olddex['native'])==oldelf['exports']and len(oldtyped['exports'])==24 and all(x.startswith('tc_')for x in oldtyped['exports']),'previous typed and JNI ABI')
 old_src={x for x in c.namelist()if x.startswith('source/')}
 req(len(old_src)==198 and set(c.namelist())==old_src|CORE_META,'previous source closure')
 return a,c,oldelf,olddex,oldtyped
def approved_inputs(repo):
 root=repo/PREF.strip('/')/'original-scene-present-jni-3d'
 extra=read(root/'release-closure-extra.txt',65536);exports=read(root/'results/exports.txt',65536)
 req(sha(extra)==EXTRA_PIN and sha(exports)==EXPORT_PIN,'approved closure/export source pin')
 extras={'source/'+x for x in extra.decode().splitlines()};syms=set(exports.decode().splitlines())
 req(len(extras)==49 and len(syms)==74,'approved49 extra +74 symbols')
 return extras,syms

def signature_and_alignment(apk,tools):
 s=cmd(tools/'apksigner','verify','--verbose','--print-certs',apk).decode()
 req('Number of signers: 1' in s.splitlines()and 'Verified using v3 scheme (APK Signature Scheme v3): true' in s.splitlines(),'real APK v3 verification')
 req(re.findall(r'^Signer #1 certificate SHA-256 digest: ([0-9a-f]{64})$',s,re.M)==[SIGNER],'exact trusted prior signer')
 req(re.findall(r'^Signer #1 public key SHA-256 digest: ([0-9a-f]{64})$',s,re.M)==[PUBKEY],'exact prior signer public key')
 cmd(tools/'zipalign','-c','-P','16','4',apk)
 req(cmd(tools/'aapt2','dump','permissions',apk).decode().strip()=='package: '+APP,'official permission check none')
def local_native_align(raw,z):
 i=z.getinfo(NATIVE);h=unpack(raw,'<4s5H3I2H',i.header_offset)
 o=i.header_offset+30+h[-2]+h[-1]
 req(i.compress_type==zipfile.ZIP_STORED and o%16384==0,'native uncompressed local 16KiB')
 return o
def source_commit(repo,local,tree,sources,z):
 req(re.fullmatch('[0-9a-f]{40}',local)and re.fullmatch('[0-9a-f]{40}',tree),'source identifiers')
 req(git(repo,'rev-parse',local+'^{tree}').decode().strip()==tree,'actual local source commit tree')
 records=git(repo,'ls-tree','-r','-z',local,'--','native-evaluation').split(b'\0')
 blobs={}
 for r in records:
  if not r:continue
  meta,path=r.split(b'\t',1);mode,kind,oid=meta.split()
  blobs[path.decode('utf-8')]=(mode,kind,oid.decode())
 total=0
 for name in sorted(sources):
  path=name[len('source/'):];mode,kind,oid=blobs[path]
  req(mode in (b'100644',b'100755')and kind==b'blob','source committed regular blob')
  data=z.read(name);req(len(data)<=1024*1024 and b'\0'not in data,'source bounded textual');data.decode('utf-8')
  total+=len(data);req(total<=16*1024*1024,'source total cap')
  req(hashlib.sha1(b'blob '+str(len(data)).encode()+b'\0'+data).hexdigest()==oid,'exact Core source Git blob')
  info=z.getinfo(name);req(info.external_attr>>16==(0o100755 if mode==b'100755'else 0o100644),'source mode exact')
 # Explicit source manifest actual release version and new component.
 src=ET.fromstring(git(repo,'show',local+':'+PREF+'voxel-opt/android/AndroidManifest.xml'))
 ns='{'+ANDROID+'}'
 req(src.get('package')==APP and src.get(ns+'versionCode')=='21'and src.get(ns+'versionName')=='0.21.0','committed manifest version')
 req({a.get(ns+'name'):a.get(ns+'exported')for a in src.findall('./application/activity')}=={k:'true'if k=='.LauncherActivity'else'false'for k in OLD_ACT+[NEW_ACT]},'committed exact activity set')
 return total
def rebuilds(root,sources,z,preview):
 a=root/'A';b=root/'B';ao=root/'A-out'/'libvoxelpreview.so';bo=root/'B-out'/'libvoxelpreview.so'
 req(a.resolve()!=b.resolve()and ao.resolve()!=bo.resolve()and not os.path.samefile(a,b)and not os.path.samefile(ao,bo),'independent rebuild directory/output identity')
 for d in (a,b):
  files=set()
  for p in (d/'source').rglob('*'):
   req(not p.is_symlink(),'rebuild source symlink')
   if p.is_file():files.add(p.relative_to(d).as_posix())
  req(files==sources,'exact extracted Core rebuild source closure')
  for n in sources:req(read(d/n,1024*1024)==z.read(n),'independent extracted rebuild source bytes')
 for p in (ao,bo):req(read(p,8*1024*1024)==preview,'independent canonical output differs from shipped bytes')
 return {'verified_distinct_source_directories':2,'exact_source_files_each':len(sources),'both_native_outputs_equal_shipped':True}
def final(a):
 oldzip,oldcore,oldelf,olddex,oldtyped=old_artifacts(a.old_apk,a.old_core)
 extra,approved=approved_inputs(a.repo)
 raw,apk=zipcheck(a.apk,16*1024*1024,1450599);core_raw,core=zipcheck(a.core,32*1024*1024,1428055)
 req(sha(raw)==NEW_APK and sha(core_raw)==NEW_CORE,'exact reviewed signed APK/Core candidate pins')
 req(set(apk.namelist())==APK_SET,'exact APK entry allowlist')
 req(all(apk.read(n)==oldzip.read(n)for n in APK_SET if n.startswith('assets/license/')),'exact prior APK license files')
 signature_and_alignment(a.apk,a.tools);native_offset=local_native_align(raw,apk)
 acts=manifest(apk.read('AndroidManifest.xml'),'0.21.0',21);d=dex(apk.read('classes.dex'));lib=apk.read(NATIVE);e=elf(lib)
 req(sha(lib)==NEW_NATIVE and e['needed']==NEEDED,'exact reviewed 74 native bytes/deps')
 req({'eglSwapBuffers','eglQuerySurface','glBlitFramebuffer'}<=e['imports'],'actual EGL presentation imports')
 scene={f'Java_io_opencore_voxelpreview_OriginalScene3DPreview_{name}':sig for name,sig in NEW_METHODS.items()}
 req(len(scene)==22 and not(set(scene)&oldelf['exports']),'exact additive22')
 expected=oldelf['exports']|set(scene)
 req(expected==approved==e['exports'] and len(expected)==74 and d['native']==olddex['native']|scene,'exact old52 + new22 JNI DEX prototypes')
 req(set('L'+APP.replace('.','/')+'/'+k[1:]+';'for k in OLD_ACT+[NEW_ACT])<=d['classes'],'all seven actual DEX Activity definitions')
 req('Lio/opencore/voxelpreview/OriginalScene3DPreview;'in d['classes'],'actual new JNI bridge class')
 req(olddex['classes']<=d['classes'],'all prior DEX classes retained')
 previous={n for n in oldcore.namelist()if n.startswith('source/')}
 sources={n for n in core.namelist()if n.startswith('source/')}
 req(not previous&extra and sources==previous|extra and len(sources)==247 and set(core.namelist())==CORE_META|sources,'exact247 Core closure')
 req(core.read(NATIVE)==lib and core.read(TYPED)==oldcore.read(TYPED)and sha(core.read(TYPED))==OLD_TYPED,'Core exact preview and unchanged typed ABI bytes')
 for name in CORE_META-{'README.txt','manifest.json',NATIVE,TYPED}:req(core.read(name)==oldcore.read(name),'exact prior typed header/license')
 req(core.read('include/typed_core.h')==core.read('source/'+PREF+'typed-core-api/typed_core.h'),'header source parity')
 for info in core.infolist():
  req(info.date_time==(1980,1,1,0,0,0)and info.compress_type==zipfile.ZIP_DEFLATED and stat.S_ISREG(info.external_attr>>16),'canonical Core metadata')
 changed={n for n in previous if oldcore.read(n)!=core.read(n)}
 req(changed=={'source/'+PREF+'voxel-opt/native/build.sh','source/'+PREF+'voxel-opt/native/exports.map'},'only approved old closure files changed')
 m=loads(core.read('manifest.json'));pm=loads(oldcore.read('manifest.json'))
 req(set(m)==set(pm)and m['version']=='0.21.0'and m['abi']=='arm64-v8a'and type(m['android_min_api'])is int and m['android_min_api']==29 and m['physical_install_tested']is False,'Core manifest exact version/scope')
 req(m['apk_sha256']==sha(raw)and m['preview_lib_sha256']==sha(lib)and m['typed_core_lib_sha256']==OLD_TYPED,'Core manifest binary digests')
 req(m['typed_core_remote_commit']==pm['typed_core_remote_commit']and m['repository']==pm['repository']and m['scope']==pm['scope'],'Core prior typed provenance/scope')
 req(m['source_remote_commit']==a.remote_commit and m['source_tree']==a.tree,'Core exact remote commit/tree')
 # Separate independently fetched blobless shallow bare repository; do
 # not accept a caller-created JSON assertion as proof of remote tree.
 req(a.remote_repo.resolve()!=a.repo.resolve() and git(a.remote_repo,'rev-parse','--is-bare-repository').decode().strip()=='true','separate remote verification repository')
 fetched=read(a.remote_repo/'FETCH_HEAD',4096).decode('ascii').splitlines()
 req(len(fetched)==1 and fetched[0]==a.remote_commit+"\t\t'"+a.remote_commit+"' of https://github.com/wenjinglabs/opencore",'read-only fetch provenance')
 req(git(a.remote_repo,'rev-parse','FETCH_HEAD').decode().strip()==a.remote_commit and git(a.remote_repo,'rev-parse','FETCH_HEAD^{tree}').decode().strip()==a.tree,'independent fetched actual remote commit/tree')
 req(git(a.remote_repo,'cat-file','-t','FETCH_HEAD').decode().strip()=='commit','actual fetched commit type')
 total=source_commit(a.repo,a.source_commit,a.tree,sources,core)
 rebuilt=rebuilds(a.rebuild_dir,sources,core,lib)
 return {'status':'ok','version':'0.21.0','version_code':21,'sdk_min':29,'sdk_target':35,'abi':'arm64-v8a','permissions':0,
         'apk_sha256':sha(raw),'apk_bytes':len(raw),'core_sha256':sha(core_raw),'core_bytes':len(core_raw),'native_sha256':sha(lib),'native_bytes':len(lib),
         'signer_sha256':SIGNER,'activities':acts,'jni_exports':len(e['exports']),'previous_jni_prototypes_unchanged':52,'additive_scene_native_prototypes':22,'previous_dex_classes_retained':len(olddex['classes']),'current_dex_classes':len(d['classes']),
         'typed_abi_exports':len(oldtyped['exports']),'typed_core_sha256':OLD_TYPED,'arm64_pt_load_16k':e['loads'],'native_zip_data_offset':native_offset,
         'source_count':len(sources),'source_text_bytes':total,'changed_old_source_count':len(changed),'source_remote_commit':a.remote_commit,'source_tree':a.tree,'remote_tree_independently_fetched':True,
         'canonical_rebuilds':rebuilt,'physical_install_tested':False}
def main():
 p=argparse.ArgumentParser()
 for field in ('repo','apk','core','old-apk','old-core','tools','remote-repo','rebuild-dir'):
  p.add_argument('--'+field,type=Path,required=True)
 for field in ('source-commit','remote-commit','tree'):p.add_argument('--'+field,required=True)
 a=p.parse_args()
 try:print(json.dumps(final(a),indent=2,sort_keys=True))
 except (ValueError,KeyError,TypeError,IndexError,UnicodeError,OSError,struct.error,subprocess.SubprocessError,zipfile.BadZipFile)as e:
  print('independent 0.21 audit rejected: '+type(e).__name__+': '+str(e),file=sys.stderr);return 2
 return 0
if __name__=='__main__':sys.exit(main())
