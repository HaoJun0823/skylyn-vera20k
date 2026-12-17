//! Ported workload and investment formulas from legacy assist/investment.rs.
//! Estimates only; L1 decides whether to invest, L2 does not invent that goal.
use std::collections::VecDeque;
const SAMPLE:u64=30;
const WINDOW:u64=600;
const MIN_EVIDENCE:u64=300;

#[derive(Debug,Clone,Copy)]
pub struct Sample {
    pub at:u64,
    pub active:bool,
    pub product:Option<i64>,
    pub entity:Option<u64>,
    pub progress:u16,
}

#[derive(Debug,Default)]
pub struct LineWork { samples:VecDeque<Sample> }

impl LineWork {
    pub fn observe(&mut self,s:Sample) {
        if self.samples.back().is_some_and(|last|s.at == last.at) { return; }
        if self.samples.back().is_some_and(|last|s.at < last.at || s.at.saturating_sub(last.at)>SAMPLE*2) {
            self.samples.clear();
        }
        self.samples.push_back(s);
        while self.samples.front().is_some_and(|old|s.at.saturating_sub(old.at)>WINDOW) {
            self.samples.pop_front();
        }
    }
    pub fn workload(&self)->(u64,u64,u32) {
        let Some(first)=self.samples.front() else{return (0,0,0);};
        let mut prev=*first;
        let mut busy=0u64;
        let mut progress=0u32;
        for s in self.samples.iter().skip(1) {
            if prev.active && s.active {
                busy=busy.saturating_add(s.at.saturating_sub(prev.at));
                if s.product==prev.product && s.entity==prev.entity {
                    progress=progress.saturating_add(u32::from(s.progress.saturating_sub(prev.progress)));
                }
            }
            prev=*s;
        }
        (prev.at.saturating_sub(first.at),busy,progress)
    }
    pub fn saturated(&self)->bool {
        let (elapsed,busy,progress)=self.workload();
        elapsed>=MIN_EVIDENCE && busy.saturating_mul(4)>=elapsed.saturating_mul(3)
            && progress>=2
    }
    pub fn representative(&self)->Option<i64> {
        self.samples.iter().rev().find(|s|s.active).and_then(|s|s.product)
    }
}

pub fn running_cost(before:i32,after:i32,unit_price:i32)->Option<i64> {
    if before<=0||after<=0||unit_price<=0||after>=before{return None;}
    // No benefit once native step rate is at its minimum; a negligible
    // improvement should not consume a construction slot or crowd the base.
    if i64::from(before-after)*10<i64::from(before){return None;}
    Some(i64::from(unit_price)*900/i64::from(after)
        -i64::from(unit_price)*900/i64::from(before))
}

pub fn funded_capacity(free:i32,price:i32,unit:i32,extra:i64,burn:i32,income:Option<i32>)->bool {
    if price<=0||unit<=0{return false;}
    // Preserve one actual next product and two minutes of projected
    // unfunded extra operations. Forecasts are never spendable money.
    let deficit=i64::from(burn.max(0)).saturating_add(extra).saturating_sub(i64::from(income.unwrap_or(0).max(0))).max(0);
    i64::from(free)>=i64::from(price).saturating_add(i64::from(unit)).saturating_add(deficit.saturating_mul(2))
}


/// Legacy sustained service demand, with duplicate/clock-reset handling.
#[derive(Debug,Default)]
pub struct ServiceLoad { samples:VecDeque<(u64,usize)> }
impl ServiceLoad {
    pub fn observe(&mut self,now:u64,count:usize){
        if self.samples.back().is_some_and(|(at,_)|now==*at){return;}
        if self.samples.back().is_some_and(|(at,_)|now<*at||now.saturating_sub(*at)>SAMPLE*2){
            self.samples.clear();
        }
        self.samples.push_back((now,count));
        while self.samples.front().is_some_and(|(at,_)|now.saturating_sub(*at)>WINDOW){
            self.samples.pop_front();
        }
    }
    pub fn sustained(&self,now:u64,threshold:usize)->bool{
        let Some(&(first,_))=self.samples.front() else{return false;};
        let Some(&(last,count))=self.samples.back() else{return false;};
        now>=last&&now-last<=SAMPLE*2&&last.saturating_sub(first)>=MIN_EVIDENCE
            &&count>=threshold
            &&self.samples.iter().filter(|(_,n)|*n>=threshold).count().saturating_mul(3)
                >=self.samples.len().saturating_mul(2)
    }
}
impl LineWork {
    pub fn saturated_at(&self,now:u64)->bool{
        self.samples.back().is_some_and(|s|now>=s.at&&now-s.at<=SAMPLE*2)
            &&self.saturated()
    }
}
