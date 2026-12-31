from pathlib import Path
import json,unicodedata,sys,re
root=Path(__file__).resolve().parents[2]
src=root/'resources'/'ptbr-books'; d=root/'datadir'
names={'BKGUIDE':'PTGUIDE','BKBEAST':'PTBEAST','BKARMS':'PTARMS','BKMAGIC1':'PTMAGIC','BKROGUE':'PTROGUE'}
upper={c:0x83+i for i,c in enumerate('ÀÁÂÃÇÉÊÍÓÔÕÚ')}
def enc(text):
 out=[];mask=[]
 for c in text:
  if c in upper:out.append(upper[c]);mask.append(1)
  elif c in 'ªº':out.append(ord('a' if c=='ª' else 'o'));mask.append(0)
  elif 32<=ord(c)<=126:out.append(ord(c));mask.append(0)
  elif c in 'àáâãçéêíóôõúü':out.append(ord(c));mask.append(1)
  else:raise ValueError(f'unsupported char {c!r}')
 return bytes(out),bytes(mask)
def spans(row):
 # Contiguous ASCII region, not any of the original book's drawing codes.
 return [(m.start(),m.end()) for m in re.finditer(b'[\x20-\x7e]+',row)]
def longest(row):
 s=spans(row)
 return max(s,key=lambda x:(x[1]-x[0],-x[0])) if s else (0,0)
def plan(name,pages):
 raw=(d/f'{name}.DAT').read_bytes()
 assert len(raw)==375*len(pages)
 output=bytearray(raw);marks=bytearray(len(raw));errs=[]
 for page,spec in enumerate(pages):
  base=page*375
  def row(i):
   assert 0<=i<15
   return output[base+i*25:base+(i+1)*25]
  def write(i,text,mode='left'):
   a,b=longest(row(i)); v,m=enc(text)
   if len(v)>b-a:
    errs.append(f'{name} p{page+1} row{i} {len(v)}>{b-a} "{text}"')
    return False
   off=base+i*25+a
   output[off:off+b-a]=b' '*(b-a);marks[off:off+b-a]=bytes(b-a)
   gap=(b-a-len(v))//2 if mode=='center' else 0
   output[off+gap:off+gap+len(v)]=v;marks[off+gap:off+gap+len(v)]=m
   return True
  if 'heading' in spec:write(0,spec['heading'])
  for k,text in spec.get('lines',{}).items():
   write(int(k),text,'center' if page==0 and name!='BKROGUE' else 'left')
  for k,entries in spec.get('fixed',{}).items():
   i=int(k)
   for x,text in entries:
    v,m=enc(text);off=base+i*25+x
    assert x+len(v)<=25
    output[off:off+len(v)]=v;marks[off:off+len(v)]=m
  if 'text' in spec:
   queue=spec['text'].split()
   start=spec.get('start',2 if 'heading' in spec else 0)
   end=spec.get('end',15)
   for i in range(start,end):
    if str(i) in spec.get('lines',{}):continue
    a,b=longest(row(i)); width=b-a
    line=''
    while queue and len(line)+(1 if line else 0)+len(queue[0])<=width:
     line+=((' ' if line else '')+queue.pop(0))
    if width:write(i,line)
   if queue:errs.append(f'{name} p{page+1} overflow: '+ ' '.join(queue))
  # All original non-ASCII art survives unchanged unless a deliberate fixed rogue label
  if name!='BKROGUE':
   assert all(output[base+j]==raw[base+j] for j in range(375) if not 32<=raw[base+j]<=126)
 return output,marks,errs
plans={};err=[]
for original,target in names.items():
 pages=json.loads((src/f'{original}.json').read_text(encoding='utf-8'))
 out,mask,errors=plan(original,pages)
 plans[target]=(out,mask);err+=errors
 print(original,len(out)//375,'pages; accents',sum(mask))
if err:
 print('\n'.join(err));sys.exit(1)
for target,(out,mask) in plans.items():
 (d/f'{target}.DAT').write_bytes(out);(d/f'{target}M.DAT').write_bytes(mask)
 print(target,'written',len(out))
