(ns shop.core)

(defn price [x] (inc x))

(defn total [xs] (reduce + (map price xs)))
