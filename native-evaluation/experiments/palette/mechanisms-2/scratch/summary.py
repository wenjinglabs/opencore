import csv,sys,statistics as st
d={}
for k,i,r,b,p,c,bw,pw,cw in csv.reader(open(sys.argv[1])):
 b,p,c,bw,pw,cw=map(float,[b,p,c,bw,pw,cw]);r=int(r)
 d.setdefault(k,[]).append([b/r/1e3,p/r/1e3,c/r/1e3,100*(c/b-1),100*(c/p-1),100*(cw/bw-1)])
for k,rows in d.items(): print(k,len(rows),*(round(st.median(x),2) for x in zip(*rows)),sep=',')
