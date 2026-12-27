# Phys 1.1.0

Phys is an independently versioned Tick SDK library. Tick 1.1.1 is unchanged. Linux managed installations can run `tick update phys` or `tick rollback phys`.

All new scalar formulas use SI units, angles in radians and absolute temperatures in kelvin. They return `f64?`: invalid domains and non-finite inputs or results return `none`. Signed forces, displacements, temperature differences and flows follow the chosen coordinate convention.

```tick
use std.phys.thermo
fn main() {
    let q = thermo.heat(2.0,4200.0,10.0) else { return }
    print(q)
}
```

The original rigid-body and spring APIs are unchanged.

## Mechanics

`use std.phys.mechanics`

- `gravitational_energy(mass: f64, gravity: f64, height: f64): f64?`
- `work(force: f64, distance: f64, angle: f64): f64?`
- `power(work: f64, seconds: f64): f64?`
- `density(mass: f64, volume: f64): f64?`
- `pressure(force: f64, area: f64): f64?`
- `gravity_force(mass_a: f64, mass_b: f64, distance: f64): f64?`
- `centripetal_acceleration(speed: f64, radius: f64): f64?`
- `spring_force(stiffness: f64, displacement: f64): f64?`
- `spring_energy(stiffness: f64, displacement: f64): f64?`
- `pendulum_period(length: f64, gravity: f64): f64?`
- `oscillator_period(mass: f64, stiffness: f64): f64?`
- `angular_momentum(inertia: f64, angular_velocity: f64): f64?`
- `torque(force: f64, arm: f64, angle: f64): f64?`

## Thermodynamics

`use std.phys.thermo`

- `ideal_gas_pressure(moles: f64, temperature: f64, volume: f64): f64?`
- `heat(mass: f64, specific_heat: f64, delta_temperature: f64): f64?`
- `linear_expansion(length: f64, coefficient: f64, delta_temperature: f64): f64?`
- `heat_flow(conductivity: f64, area: f64, delta_temperature: f64, thickness: f64): f64?`
- `carnot_efficiency(cold: f64, hot: f64): f64?`

## Electricity and magnetism

`use std.phys.electricity`

- `voltage(current: f64, resistance: f64): f64?`
- `current(voltage: f64, resistance: f64): f64?`
- `resistance(voltage: f64, current: f64): f64?`
- `power(voltage: f64, current: f64): f64?`
- `capacitor_energy(capacitance: f64, voltage: f64): f64?`
- `coulomb_force(charge_a: f64, charge_b: f64, distance: f64): f64?`
- `electric_field(charge: f64, distance: f64): f64?`
- `magnetic_flux(field: f64, area: f64, angle: f64): f64?`

## Waves and optics

`use std.phys.waves`

- `frequency(period: f64): f64?`
- `speed(frequency: f64, wavelength: f64): f64?`
- `wavelength(speed: f64, frequency: f64): f64?`
- `photon_energy(frequency: f64): f64?`
- `refractive_index(speed: f64): f64?`
- `lens_image_distance(focal_length: f64, object_distance: f64): f64?`

## Fluid mechanics

`use std.phys.fluids`

- `hydrostatic_pressure(density: f64, gravity: f64, depth: f64): f64?`
- `buoyancy(density: f64, gravity: f64, volume: f64): f64?`
- `flow_rate(area: f64, velocity: f64): f64?`
- `dynamic_pressure(density: f64, speed: f64): f64?`

## Constants

`use std.phys.constants`

- `light_speed(): f64`
- `planck(): f64`
- `boltzmann(): f64`
- `elementary_charge(): f64`
- `avogadro(): f64`
- `gas_constant(): f64`
- `gravitational_constant(): f64`
- `standard_gravity(): f64`

## Assumptions

- Pendulum period: small-angle approximation.
- Ideal gas: idealized equation of state. Heat flow: steady one-dimensional conduction.
- Coulomb force: signed along the line between charges (negative for attraction).
- Thin lens: signed distances and ideal paraxial lens approximation.
- Hydrostatic pressure: constant density and gravity. Buoyancy gives magnitude.
- This is not a complete multiphysics solver; relativistic, quantum, fluid simulation and numerical field solvers are not included.

## Verification

Run `tick run bootstrap/stdlib_phys_formulas_conformance.tk --release` and `tick run bootstrap/stdlib_phys_conformance.tk --release` from the source tree with its stdlib.
