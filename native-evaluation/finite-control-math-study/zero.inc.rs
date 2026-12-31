        let dt=finite(dt).clamp(0.0,0.1);
        // Zero (including -0) dt means no axis iteration, but the
        // original jump-attempt and explicit action still apply after
        // identical yaw/pitch update; do not drop either operation.
        if dt==0.0 {
            if action&4!=0 && standing(&self.world,self.position) {self.vertical=JUMP_SPEED;}
            return self.apply_action(action)
        }
        let mut s=finite(strafe).clamp(-1.0,1.0);
        let mut f=finite(forward).clamp(-1.0,1.0);
        let (vx,vz)=if s==0.0&&f==0.0&&self.yaw.is_finite(){
            // Finite yaw -> finite trig; any signs of zero give a zero
            // movement amount and move_axis returns before world/state.
            (0.0,0.0)
        }else{
            // Public legacy yaw may be nonfinite: keep original math
            // there (NaN times zero is not a zero movement amount).
            let mag=(s*s+f*f).sqrt();
            if mag>1.0 {s/=mag; f/=mag;}
            let (sy,cy)=self.yaw.sin_cos();
            ((cy*s+sy*f)*SPEED,(sy*s-cy*f)*SPEED)
        };
