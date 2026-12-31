package org.json;
import java.util.*;
public class JSONArray {
    final ArrayList<Object> items=new ArrayList<>();
    public JSONArray(){}
    public JSONArray(String s)throws JSONException{Object o=new JSONObject.Parser(s).parse();if(!(o instanceof JSONArray))throw new JSONException("array");items.addAll(((JSONArray)o).items);}
    public JSONArray(Collection<?> c){items.addAll(c);}
    public JSONArray put(Object v){items.add(v==null?JSONObject.NULL:v);return this;}
    public JSONArray put(int i,Object v){while(items.size()<=i)items.add(JSONObject.NULL);items.set(i,v==null?JSONObject.NULL:v);return this;}
    public int length(){return items.size();}
    public Object get(int i)throws JSONException{if(i<0||i>=items.size())throw new JSONException("index");return items.get(i);}
    public Object opt(int i){return i<0||i>=items.size()?null:items.get(i);}
    public JSONObject getJSONObject(int i)throws JSONException{Object o=get(i);if(!(o instanceof JSONObject))throw new JSONException("object");return (JSONObject)o;}
    public JSONObject optJSONObject(int i){Object o=opt(i);return o instanceof JSONObject?(JSONObject)o:null;}
    public String getString(int i)throws JSONException{Object o=get(i);if(!(o instanceof String))throw new JSONException("string");return (String)o;}
    public Object remove(int i){return i>=0&&i<items.size()?items.remove(i):null;}
    public String toString(){StringJoiner s=new StringJoiner(",","[","]");for(Object v:items)s.add(JSONObject.valueToString(v));return s.toString();}
    public String toString(int indent){return toString();}
}
