(ns myapp.core
  (:require [clojure.string :as str]))

(defn greet
  "Greets a user"
  [name]
  (str "Hello, " name "!"))

(defn add
  [a b]
  (+ a b))
