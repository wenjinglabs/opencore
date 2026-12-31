package io.opencore.voxelpreview;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;

/** Read-only single NMOD1 declaration inspection. The Rust strict parser is authoritative. */
final class NativeModInspector {
    static final int MAX_INPUT=64*1024, HEADER=84, MIN_REPORT=94, MAX_REPORT=863;
    private static final int[] FIELD_LIMITS={48,17,512,96,96};
    private static native byte[] nativeInspectNativeMod(byte[] data);
    private NativeModInspector(){}

    static String inspect(byte[] selected)throws IOException {
        if(selected==null||selected.length==0||selected.length>MAX_INPUT)throw new IOException("NMOD1 input length");
        System.loadLibrary("voxelpreview");
        return describe(selected,nativeInspectNativeMod(selected));
    }
    private static void require(boolean okay,String field)throws IOException {
        if(!okay)throw new IOException("NMI1 invalid: "+field);
    }
    private static int u16(byte[] b,int at){return(b[at]&255)|((b[at+1]&255)<<8);}
    private static boolean zero(byte[] b,int from,int to){
        for(int i=from;i<to;i++)if(b[i]!=0)return false;return true;
    }
    private static String hex(byte[] b,int from,int len){
        char[] out=new char[len*2];String table="0123456789abcdef";
        for(int i=0;i<len;i++){int v=b[from+i]&255;out[i*2]=table.charAt(v>>>4);out[i*2+1]=table.charAt(v&15);}
        return new String(out);
    }
    private static boolean resource(String s,String owner){
        if(s.length()>96||!s.startsWith(owner+":"))return false;
        return s.substring(owner.length()+1).matches("[a-z0-9_.\\-/]+");
    }
    private static boolean version(String s){
        if(!s.matches("(0|[1-9][0-9]{0,4})\\.(0|[1-9][0-9]{0,4})\\.(0|[1-9][0-9]{0,4})"))return false;
        for(String c:s.split("\\."))if(Integer.parseInt(c)>65535)return false;
        return true;
    }
    private static String key(String part){
        int eq=part.indexOf('=');return eq<0?part:part.substring(0,eq);
    }
    private static boolean canonicalState(String s,String owner){
        String[] fields=s.split("\t",-1);
        if(fields.length>17||!resource(fields[0],owner))return false;
        String last="";
        for(int i=1;i<fields.length;i++){
            String part=fields[i];int eq=part.indexOf('=');
            if(eq<=0||eq!=part.lastIndexOf('='))return false;
            String k=part.substring(0,eq),v=part.substring(eq+1);
            if(!k.matches("[a-z0-9_.-]{1,64}")||!v.matches("[a-z0-9_.\\-/:]{1,128}")||k.compareTo(last)<=0)return false;
            last=k;
        }
        return true;
    }
    private static String least(String x,String y){return x==null||y.compareTo(x)<0?y:x;}

    /** Metadata-only consistency gate on successful native reports, not a second executable mod parser. */
    private static void verifySelected(byte[] input,String owner,String version,int states,int items,int recipes,
            String firstState,String firstItem,String firstRecipe)throws IOException{
        for(byte b:input){int c=b&255;require((c>=32&&c<=126)||c==9||c==10,"selected ASCII");}
        String[] lines=new String(input,StandardCharsets.US_ASCII).split("\n",-1);
        int len=lines.length;
        if(len>0&&lines[len-1].isEmpty())len--;
        require(len>=1&&len<=1024,"line count");
        String[] h=lines[0].split("\t",-1);
        require(h.length==3&&"NMOD1".equals(h[0])&&owner.equals(h[1])&&version.equals(h[2]),"selected package/version");
        int s=0,it=0,re=0;
        String minState=null,minItem=null,minRecipe=null;
        for(int j=1;j<len;j++){
            require(!lines[j].isEmpty()&&lines[j].length()<=512,"selected line");
            String[] f=lines[j].split("\t",-1);
            for(String field:f)require(!field.isEmpty(),"selected empty field");
            require(f.length>=2,"selected record");
            switch(f[0]){
                case "block":break;
                case "state":{
                    s++;
                    String[] props=Arrays.copyOfRange(f,2,f.length);
                    Arrays.sort(props,(a,b)->key(a).compareTo(key(b)));
                    StringBuilder normalized=new StringBuilder(f[1]);
                    for(String prop:props)normalized.append('\t').append(prop);
                    minState=least(minState,normalized.toString());break;
                }
                case "item":it++;minItem=least(minItem,f[1]);break;
                case "recipe":re++;minRecipe=least(minRecipe,f[1]);break;
                // One selected package cannot satisfy any declared dependency; never display a false success.
                default:throw new IOException("NMI1 success contains unresolved/unknown record");
            }
        }
        require(s==states&&it==items&&re==recipes,"selected declaration counts");
        require(firstState.equals(minState==null?"":minState)&&firstItem.equals(minItem==null?"":minItem)
            &&firstRecipe.equals(minRecipe==null?"":minRecipe),"selected first canonical names");
    }

    static String describe(byte[] selected,byte[] report)throws IOException {
        require(selected!=null&&selected.length>0&&selected.length<=MAX_INPUT,"selected size");
        require(report!=null&&report.length>=MIN_REPORT&&report.length<=MAX_REPORT,"report size");
        require(report[0]=='N'&&report[1]=='M'&&report[2]=='I'&&report[3]=='1',"report magic");
        int status=u16(report,4),v=u16(report,6),builtins=u16(report,8);
        int ext=u16(report,10),items=u16(report,12),recipes=u16(report,14),packages=u16(report,16);
        require(status<=30&&v==2&&builtins==115&&u16(report,18)==0,"report status/registry");
        int offset=HEADER;
        String[] fields=new String[5];
        for(int i=0;i<fields.length;i++){
            require(offset+2<=report.length,"field length");
            int len=u16(report,offset);offset+=2;
            require(len<=FIELD_LIMITS[i]&&len<=report.length-offset,"field bounds");
            for(int j=0;j<len;j++){
                int c=report[offset+j]&255;
                require((c>=32&&c<=126)||(i==2&&c==9),"field ASCII");
            }
            fields[i]=new String(report,offset,len,StandardCharsets.US_ASCII);offset+=len;
        }
        require(offset==report.length,"trailing bytes");
        if(status!=0){
            require(ext==0&&items==0&&recipes==0&&packages==0&&zero(report,20,84),"error data sentinel");
            for(String field:fields)require(field.isEmpty(),"error string sentinel");
            return "原生 Rust NMOD1 声明检查未通过："+STATUS[status]+"（代码 "+status+"）。"
                +"\n未生成包/状态/物品/配方统计或指纹。没有安装、运行或修改任何世界。";
        }
        require(packages==1&&ext<=4096&&items<=1024&&recipes<=1024
                &&(long)ext+items+recipes<=1023,"reported declaration counts");
        String owner=fields[0];
        require(owner.matches("[a-z0-9_.-]{1,48}")&&!owner.equals("minecraft")&&!owner.equals("opencore"),"package namespace");
        require(version(fields[1]),"version");
        require((ext==0&&fields[2].isEmpty())||(ext>0&&canonicalState(fields[2],owner)),"state sample");
        require((items==0&&fields[3].isEmpty())||(items>0&&resource(fields[3],owner)),"item sample");
        require((recipes==0&&fields[4].isEmpty())||(recipes>0&&resource(fields[4],owner)),"recipe sample");
        require(!zero(report,20,52)&&!zero(report,52,84),"hash sentinel");
        verifySelected(selected,owner,fields[1],ext,items,recipes,fields[2],fields[3],fields[4]);
        StringBuilder text=new StringBuilder("原生 Rust NMOD1 声明检查通过（只读）");
        text.append("\n包：").append(owner).append(" · ").append(fields[1])
            .append("\n已检查包数量：").append(packages)
            .append("\n登记表 v").append(v).append("，内置状态 ").append(builtins).append("，新增声明状态 ").append(ext)
            .append("\n物品声明：").append(items).append("；无序配方声明：").append(recipes)
            .append("\n\n状态登记表 SHA-256：\n").append(hex(report,20,32))
            .append("\n包内容 SHA-256：\n").append(hex(report,52,32));
        if(ext>0)text.append("\n\n首个规范状态：").append(fields[2].replace('\t',' '));
        if(items>0)text.append("\n首个物品：").append(fields[3]);
        if(recipes>0)text.append("\n首个配方：").append(fields[4]);
        text.append("\n\n指纹表示内容身份，不是数字签名、信任或 Minecraft 兼容性认证。此处只验证原创声明及引用，不实装方块行为、配方制作、Java/JAR/脚本或任何模组，原生世界和 VXL1 存档均不改变。");
        return text.toString();
    }
    private static final String[] STATUS={
        "通过","空文件或输入长度无效","包含非 ASCII 文本","超过声明限制","NMOD1 文件头无效",
        "名称无效","命名空间无效或保留","版本格式无效","声明记录格式错误","数字格式错误",
        "未知声明记录","不支持的行为（只支持规定的声明）","重复包","重复依赖",
        "缺少依赖（只检查当前一个本地文件，不自动查找或下载依赖）",
        "依赖版本不匹配","依赖循环","重复方块声明","重复状态声明","引用未知方块",
        "方块未声明完整状态","重复物品声明","引用未知物品","重复配方声明",
        "配方冲突","配方循环","数量或堆叠限制错误","引用未声明依赖","包身份不匹配",
        "状态登记表校验失败","原生内部错误"
    };

    // Original sample exactly from native-evaluation/native-mod-manifest/samples/native-demo.nmod.
    // Manual copy/export only. It contains no executable code, external assets, or live-world changes.
    static byte[] sampleBytes(){
        return SAMPLE.getBytes(StandardCharsets.US_ASCII);
    }
    private static final String SAMPLE=
        "NMOD1\tnative_demo\t1.0.0\n"+
        "block\tnative_demo:amber_tile\tstorage_only\n"+
        "state\tnative_demo:amber_tile\tfinish=matte\n"+
        "block\tnative_demo:slate_chunk\tstorage_only\n"+
        "state\tnative_demo:slate_chunk\tgrade=rough\n"+
        "item\tnative_demo:amber_tile\t32\tblock_state\tnative_demo:amber_tile\tfinish=matte\n"+
        "item\tnative_demo:slate_chunk\t64\tblock_state\tnative_demo:slate_chunk\tgrade=rough\n"+
        "recipe\tnative_demo:make_amber_tile\tshapeless\tnative_demo:amber_tile\t1\tnative_demo:slate_chunk=2\n";
}
