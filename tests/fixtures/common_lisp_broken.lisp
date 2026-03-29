(defun factorial (n)
  "Compute factorial of N"
  #| This uses a simple recursive approach |#
  (if (<= n 1)
    1
    (* n (factorial (- n 1)
