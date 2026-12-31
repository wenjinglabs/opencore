package org.json;
import java.util.*;
/** Test-only strict JSON object model for JDK checks. Not Android org.json or production app code. */
public class JSONObject {
    public static final Object NULL=new Object(){public String toString(){return "null";}};
    final LinkedHashMap<String,Object> data=new LinkedHashMap<>();
    public JSONObject(){}
    public JSONObject(String text)throws JSONException{
        Object obj=new Parser(text).parse(); if(!(obj instanceof JSONObject))throw new JSONException("object");
        data.putAll(((JSONObject)obj).data);
    }
    public JSONObject put(String k,Object v)throws JSONException{
        if(k==null)throw new JSONException("key");if(v==null)data.remove(k);else data.put(k,v);return this;
    }
    public Object get(String k)throws JSONException{if(!data.containsKey(k))throw new JSONException("missing "+k);return data.get(k);}
    public Object opt(String k){return data.get(k);}
    public boolean has(String k){return data.containsKey(k);}
    public boolean isNull(String k){return opt(k)==null||opt(k)==NULL;}
    public String getString(String k)throws JSONException{Object v=get(k);if(!(v instanceof String))throw new JSONException(k);return (String)v;}
    public String optString(String k){return optString(k,"");}
    public String optString(String k,String fallback){Object v=opt(k);return v==null||v==NULL?fallback:String.valueOf(v);}
    public int optInt(String k,int def){Object v=opt(k);return v instanceof Number?((Number)v).intValue():def;}
    public int optInt(String k){return optInt(k,0);}
    public int getInt(String k)throws JSONException{Object v=get(k);if(!(v instanceof Number))throw new JSONException(k);return ((Number)v).intValue();}
    public long getLong(String k)throws JSONException{Object v=get(k);if(!(v instanceof Number))throw new JSONException(k);return ((Number)v).longValue();}
    public long optLong(String k,long def){Object v=opt(k);return v instanceof Number?((Number)v).longValue():def;}
    public boolean getBoolean(String k)throws JSONException{Object v=get(k);if(!(v instanceof Boolean))throw new JSONException(k);return (Boolean)v;}
    public boolean optBoolean(String k,boolean def){Object v=opt(k);return v instanceof Boolean?(Boolean)v:def;}
    public boolean optBoolean(String k){return optBoolean(k,false);}
    public JSONObject getJSONObject(String k)throws JSONException{Object v=get(k);if(!(v instanceof JSONObject))throw new JSONException(k);return (JSONObject)v;}
    public JSONObject optJSONObject(String k){Object v=opt(k);return v instanceof JSONObject?(JSONObject)v:null;}
    public JSONArray getJSONArray(String k)throws JSONException{Object v=get(k);if(!(v instanceof JSONArray))throw new JSONException(k);return (JSONArray)v;}
    public JSONArray optJSONArray(String k){Object v=opt(k);return v instanceof JSONArray?(JSONArray)v:null;}
    public int length(){return data.size();}
    public Object remove(String k){return data.remove(k);}
    public Iterator<String> keys(){return data.keySet().iterator();}
    public String toString(){StringJoiner s=new StringJoiner(",","{","}");for(Map.Entry<String,Object> e:data.entrySet())s.add(quote(e.getKey())+":"+valueToString(e.getValue()));return s.toString();}
    public String toString(int indent){return toString();}
    public static String quote(String s){StringBuilder b=new StringBuilder("\"");for(int i=0;i<s.length();i++){char c=s.charAt(i);switch(c){case '\\':case '"':b.append('\\').append(c);break;case '\b':b.append("\\b");break;case '\f':b.append("\\f");break;case '\r':b.append("\\r");break;case '\n':b.append("\\n");break;case '\t':b.append("\\t");break;default:if(c<32)b.append(String.format("\\u%04x",(int)c));else b.append(c);}}return b.append('"').toString();}
    static String valueToString(Object o){if(o==null||o==NULL)return "null";return o instanceof String?quote((String)o):o.toString();}
    static final class Parser{
        final String s;int i; Parser(String s){this.s=s;}
        Object parse()throws JSONException {Object v=value();ws();if(i!=s.length())fail();return v;}
        void ws(){while(i<s.length()&&" \t\r\n".indexOf(s.charAt(i))>=0)i++;}
        boolean take(char c){ws();if(i<s.length()&&s.charAt(i)==c){i++;return true;}return false;}
        void expect(char c)throws JSONException{if(!take(c))fail();}
        void fail()throws JSONException{throw new JSONException("malformed JSON");}
        Object value()throws JSONException{
            ws(); if(i>=s.length())fail();
            if(s.charAt(i)=='"')return str();
            if(take('{')){JSONObject o=new JSONObject();if(take('}'))return o;do{String k=str();expect(':');if(o.has(k))fail();o.put(k,value());}while(take(','));expect('}');return o;}
            if(take('[')){JSONArray a=new JSONArray();if(take(']'))return a;do{a.put(value());}while(take(','));expect(']');return a;}
            for(String t:new String[]{"true","false","null"})if(s.startsWith(t,i)){i+=t.length();return t.equals("true")?Boolean.TRUE:t.equals("false")?Boolean.FALSE:NULL;}
            java.util.regex.Matcher m=java.util.regex.Pattern.compile("-?(?:0|[1-9][0-9]*)(?:\\.[0-9]+)?(?:[eE][+-]?[0-9]+)?").matcher(s);
            m.region(i,s.length()); if(!m.lookingAt())fail();String n=m.group();i=m.end();
            try{if(n.contains(".")||n.toLowerCase().contains("e"))return Double.valueOf(n);long v=Long.parseLong(n);return Long.valueOf(v);}catch(NumberFormatException e){fail();return null;}
        }
        String str()throws JSONException{
            expect('"');StringBuilder b=new StringBuilder();
            while(i<s.length()){
                char c=s.charAt(i++);if(c=='"')return b.toString();
                if(c<32)fail();
                if(c!='\\'){b.append(c);continue;}
                if(i>=s.length())fail();c=s.charAt(i++);
                switch(c){case '"':case '\\':case '/':b.append(c);break;case 'b':b.append('\b');break;case 'f':b.append('\f');break;case 'n':b.append('\n');break;case 'r':b.append('\r');break;case 't':b.append('\t');break;
                case 'u':try{b.append((char)Integer.parseInt(s.substring(i,i+4),16));i+=4;}catch(Exception e){fail();}break;default:fail();}
            }fail();return null;
        }
    }
}
