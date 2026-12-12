import {test} from "node:test";
import assert from "node:assert/strict";
import {Cache,category,titleOf,phase,graph,sample,toggle,resetsCheck} from "../ui/presentation.ts";
test("Thumbnails include misses, evict old entries and discard backdrops",()=>{
 const cache=new Cache();
 for(let i=0;i<100;i++)cache.put(i,{icon:String(i),backdrop:"never"});
 assert.equal(cache.get(3),undefined);
 assert.equal(cache.get(4).icon,"4");
 assert.equal(cache.get(99).backdrop,undefined);
 cache.put(100,{});assert.ok(cache.get(100));
});
test("Friendly names and conservative labels",()=>{
 assert.equal(titleOf("example.pkg",{title:"  "}),"example.pkg");
 assert.equal(titleOf("example.pkg",{title:"Example"}),"Example");
 assert.deepEqual(["gd","gp","ac","xx"].map(category),["Base game","Update","DLC","XX"]);
});
test("Speed samples stay bounded and gaps break the trace",()=>{
 let points=[];
 for(let i=1;i<400;i++)points=sample(points,i*250,i);
 assert.equal(points.length,180);
 assert.equal(sample(points,100000,NaN),points);
 points=sample(points,151000,5);
 assert.ok(points[0].ms>=91000);
 assert.equal(graph(points).split("M").length,3);
 assert.equal(graph([]),"");
});
test("Selection toggles preserve previous set and receiver edits reset checks",()=>{
 const selected=new Set([2]);
 assert.deepEqual([...toggle(selected,3)],[2,3]);
 assert.deepEqual([...toggle(selected,2)],[]);
 assert.ok(resetsCheck({local:""}));
 assert.ok(!resetsCheck({notify:true,recursive:true,automatic:false}));
});
test("Active, paused and uncertain states do not imply installation",()=>{
 assert.equal(phase(true),"Transferring");
 assert.equal(phase(false,"Outcome uncertain"),"Outcome uncertain");
 assert.equal(phase(false,undefined,true),"Awaiting confirmation");
 assert.equal(phase(false,undefined,false,true),"Transfer reported complete");
});
