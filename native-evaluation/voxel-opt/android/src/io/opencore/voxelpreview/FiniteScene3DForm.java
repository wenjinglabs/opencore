package io.opencore.voxelpreview;

/** Strict local-only, explicit original fixed NWP2 sample form. No URI/path/credential,
 * new random seed, automatic spawn fallback or persisted configuration. */
final class FiniteScene3DForm {
    static final class Target {
        final int x,y,z;final float fx,fy,fz;
        Target(int x,int y,int z,float fx,float fy,float fz){
            if(!FiniteScene3DInfo.center(x,y,z)||!FiniteScene3DInfo.feet(fx,fy,fz))throw new IllegalArgumentException("signed center or local feet");
            this.x=x;this.y=y;this.z=z;this.fx=fx;this.fy=fy;this.fz=fz;
        }
    }
    static int integer(String value){
        if(value==null||value.length()>14)throw new IllegalArgumentException("integer");
        String v=value.trim();if(!v.matches("-?[0-9]{1,10}"))throw new IllegalArgumentException("integer");
        try{return Integer.parseInt(v);}catch(NumberFormatException e){throw new IllegalArgumentException("signed integer");}
    }
    static float decimal(String value){
        if(value==null||value.length()>16)throw new IllegalArgumentException("decimal");
        String v=value.trim();if(!v.matches("-?(?:[0-9]{1,5}(?:\\.[0-9]{1,6})?|\\.[0-9]{1,6})"))throw new IllegalArgumentException("decimal");
        float f=Float.parseFloat(v);if(!Float.isFinite(f))throw new IllegalArgumentException("finite feet");return f;
    }
    static float[] localFeet(String fx,String fy,String fz){
        float x=decimal(fx),y=decimal(fy),z=decimal(fz);
        if(!FiniteScene3DInfo.feet(x,y,z))throw new IllegalArgumentException("local feet");
        return new float[]{x,y,z};
    }
    static Target target(String x,String y,String z,String fx,String fy,String fz){
        return new Target(integer(x),integer(y),integer(z),decimal(fx),decimal(fy),decimal(fz));
    }
    static FiniteScene3DRoute.Open open(boolean create,String seed,String x,String y,String z,String fx,String fy,String fz,int profile){
        Target t=target(x,y,z,fx,fy,fz);
        return new FiniteScene3DRoute.Open(create,integer(seed),t.x,t.y,t.z,t.fx,t.fy,t.fz,profile);
    }
}
