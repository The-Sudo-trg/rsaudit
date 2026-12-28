-- A Lean model of a fixed parser. It is not extracted from the Rust code.
def parse : List UInt8 → Option (List UInt8)
  | [] => none
  | n :: rest => if n.toNat ≤ rest.length then some (rest.take n.toNat) else none

theorem parse_length (n : UInt8) (rest out : List UInt8)
    (h : parse (n :: rest) = some out) : out.length = n.toNat := by
  simp only [parse] at h
  split at h
  · injection h with h
    subst h
    simp [List.length_take]
    omega
  · contradiction
